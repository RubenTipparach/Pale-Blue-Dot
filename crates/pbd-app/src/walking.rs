//! First-person planetary walking. Avian integrates the body; CPU cap queries
//! resolve its contact against the same hex triangles drawn by the GPU.
//! This surface motor does not yet supply cave or decorative-tree collisions.

use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::{
    app::{RunFixedMainLoop, RunFixedMainLoopSystems},
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    transform::TransformSystems,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use pbd_core::settlement::pieces::{BuildingSolids, Frame};
use pbd_core::world_frame::SimOrigin;

use crate::{
    CelestialScene, PhysicsFrame,
    flight_view::{
        FlightCamera, FlightInputState, FlightViewConfig, FlightViewInput, FlightViewPostPhysics,
        MOUSE_LOOK_SENSITIVITY, PilotShip, teleport_pilot,
    },
    planet::{PlanetContact, planet_radius},
};

pub const EYE_HEIGHT: f32 = 1.6;
/// A grounded rise in one step this size, m, is a step climbed and is eased
/// on the eye over [`STEP_EASE_S`] (`mission-playthrough` 4.7).
const STEP_EASE_MIN_M: f32 = 0.12;
const STEP_EASE_MAX_M: f32 = 1.6;
/// A swimmer's head this far into a roof, m, is held under it.
const SWIM_ROOF_HOLD_M: f64 = 0.6;
/// How fast the eye catches up a step, s (the lag falls by e each).
const STEP_EASE_S: f32 = 0.06;
pub const HALF_HEIGHT: f32 = 0.9;
const BODY_RADIUS: f32 = 0.3;
pub(crate) const CONTACT_SKIN: f32 = 0.015;
const PITCH_LIMIT: f32 = 89.0 * std::f32::consts::PI / 180.0;

/// What the walker meets that is not terrain: the walls, posts, chimneys,
/// doors, floors and stairs of the towns standing (`cities-in-the-world`
/// slices 2a and 2b). Planet-local, as the walker is.
#[derive(Resource, Default, Clone)]
pub struct Structures(pub Vec<pbd_core::settlement::pieces::BuildingSolids>);

/// How far under a grounded walker a floor still holds it (`tenebris-towns`
/// section 4): the steepest stair line at a run, and well under a terrace's
/// one-metre layer, so a walker still steps off a ledge.
const HOLD_M: f32 = 0.35;

/// The tallest rise a walker climbs on its own with auto step off
/// (`player-settings` design 5): a stair's, which is [`HOLD_M`]. Town and
/// deck risers are 0.19 to 0.25 m; a terrain layer is a metre.
pub const MANUAL_STEP_M: f32 = HOLD_M;

impl WalkingConfig {
    /// The tallest rise a grounded walker walks up without a jump.
    pub fn climb_m(&self) -> f32 {
        if self.auto_step {
            self.step_height
        } else {
            self.step_height.min(MANUAL_STEP_M)
        }
    }
}

/// A piece the walker stands on that is not terrain: a town's, by its place
/// in [`Structures`]. (A ship's deck under sail was one too, until the cog
/// was retired, `retire-rowboat-and-cog`.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Town(usize),
    /// A player's building, by its place in [`PlayerStructures`]
    /// (`player-building`).
    Build(usize),
    /// A road cell standing (`townsfolk` design 10a), by its place in
    /// [`crate::roads::RoadPieces`].
    Road(usize),
    /// A hex ship's deck, by its ship (`vehicle-yards` 11.4): a piece that
    /// moves, asked in its local frame.
    Ship(Entity),
}

/// The player's buildings' solids (`player-building` design B4), one a
/// plot, kept by `builds` apart from the towns' [`Structures`] so neither
/// moves the other's indices.
#[derive(Resource, Default, Clone)]
pub struct PlayerStructures(pub Vec<pbd_core::settlement::pieces::BuildingSolids>);

/// Everything the walker meets that is not terrain, asked together: the
/// towns' pieces.
///
/// Each is asked in its own space through the origin, in f64
/// (`world-frames` 10.3): a town's frame is a planet frame. Every point
/// given is a planet point in f64 (`SimOrigin::to_world`), and every floor
/// comes back as an f64 radius, so a walker on a town floor is not stood on
/// a half-millimetre stair.
#[derive(Clone, Copy)]
pub(crate) struct Meets<'a> {
    pub towns: Option<&'a Structures>,
    pub builds: Option<&'a PlayerStructures>,
    /// The road cells standing: a road's slope is the walker's floor, as a
    /// street step's pitch line is.
    pub roads: Option<&'a crate::roads::RoadPieces>,
    /// The townspeople's circles (`townsfolk` decision 25), asked after the
    /// towns' pieces.
    pub people: Option<&'a crate::townsfolk::TownsfolkSolids>,
    /// The hex ships' decks (`vehicle-yards` 11.4), always asked, in their
    /// local frames.
    pub ships: Option<&'a crate::ships::ShipDecks>,
    pub origin: SimOrigin,
    /// The pieces near the body, picked once a step: asked in place of
    /// every town's, build's and road's (`memory-leak`, towns at 60 fps:
    /// every probe of every sweep walked them all).
    pub near: Option<&'a [(Piece, &'a BuildingSolids)]>,
}

impl Default for Meets<'_> {
    fn default() -> Self {
        Self {
            towns: None,
            builds: None,
            roads: None,
            people: None,
            ships: None,
            origin: crate::sim_origin::SimFrame::default().0,
            near: None,
        }
    }
}

impl<'a> Meets<'a> {
    fn of(world: &'a World) -> Self {
        Self {
            towns: world.get_resource::<Structures>(),
            builds: world.get_resource::<PlayerStructures>(),
            roads: world.get_resource::<crate::roads::RoadPieces>(),
            people: world.get_resource::<crate::townsfolk::TownsfolkSolids>(),
            ships: world.get_resource::<crate::ships::ShipDecks>(),
            origin: crate::sim_origin::origin_of(world),
            near: None,
        }
    }

    /// Every piece whose plan reaches within `margin_m` of the planet point
    /// `point`.
    fn near_to(&self, point: DVec3, margin_m: f64) -> Vec<(Piece, &'a BuildingSolids)> {
        self.all_pieces()
            .filter(|(_, b, frame, local)| {
                // Its own quick miss's measure: across its plan, whatever the
                // height (`BuildingSolids::stand_in`).
                let p = self.in_frame(frame, *local, point);
                f64::from(Vec2::new(p.x, p.z).length()) <= f64::from(b.reach_m) + margin_m
            })
            .map(|(n, b, _, _)| (n, b))
            .collect()
    }

    /// Each piece, the frame it is asked in, and whether that frame is a
    /// local one (a ship's deck's is).
    fn pieces(&self) -> impl Iterator<Item = (Piece, &'a BuildingSolids, Frame, bool)> + use<'a> {
        let near = self
            .near
            .into_iter()
            .flatten()
            .map(|&(n, b)| (n, b, b.frame, false));
        let all = self
            .near
            .is_none()
            .then(|| self.all_pieces())
            .into_iter()
            .flatten();
        near.chain(all).chain(self.ship_decks())
    }

    /// The ships' decks, each in its local frame.
    fn ship_decks(
        &self,
    ) -> impl Iterator<Item = (Piece, &'a BuildingSolids, Frame, bool)> + use<'a> {
        self.ships.into_iter().flat_map(|s| {
            s.list
                .iter()
                .map(|d| (Piece::Ship(d.ship), &d.solids, d.solids.frame, true))
        })
    }

    /// Every piece standing, wherever it is.
    fn all_pieces(
        &self,
    ) -> impl Iterator<Item = (Piece, &'a BuildingSolids, Frame, bool)> + use<'a> {
        let towns = self.towns.into_iter().flat_map(move |s| {
            s.0.iter()
                .enumerate()
                .map(move |(n, b)| (Piece::Town(n), b, b.frame, false))
        });
        let builds = self.builds.into_iter().flat_map(move |s| {
            s.0.iter()
                .enumerate()
                .map(move |(n, b)| (Piece::Build(n), b, b.frame, false))
        });
        let roads = self.roads.into_iter().flat_map(move |r| {
            r.solids
                .iter()
                .enumerate()
                .map(move |(n, b)| (Piece::Road(n), b, b.frame, false))
        });
        towns.chain(builds).chain(roads)
    }

    /// The planet point `point` in `frame`, asked in the frame's space.
    fn in_frame(&self, frame: &Frame, local: bool, point: DVec3) -> Vec3 {
        frame.local_f64(if local {
            point - self.origin.origin
        } else {
            point
        })
    }

    /// The radius from the planet's centre of the point `p` of `frame`.
    fn radius_of(&self, frame: &Frame, local: bool, p: Vec3) -> f64 {
        let w = frame.world_f64(p);
        if local { w + self.origin.origin } else { w }.length()
    }

    /// At a foot: the highest floor within `reach` above it, with the piece
    /// it is of, and the lowest underside of one above that, as radii (the
    /// floor in f64).
    fn stand(&self, feet: DVec3, reach: f32) -> (Option<(f64, Piece)>, Option<f32>) {
        let mut floor: Option<(f64, Piece)> = None;
        let mut ceiling: Option<f32> = None;
        for (n, b, frame, local) in self.pieces() {
            let p = self.in_frame(&frame, local, feet);
            let (f, c) = b.stand_in(p, reach);
            let at = |y: f32| self.radius_of(&frame, local, Vec3::new(p.x, y, p.z));
            if let Some(f) = f.map(at)
                && floor.is_none_or(|(a, _)| f > a)
            {
                floor = Some((f, n));
            }
            ceiling = match (ceiling, c.map(|y| at(y) as f32)) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        (floor, ceiling)
    }

    /// The way out of the solid that holds a body at `centre`, along the
    /// ground: the face a refused move slides along.
    fn push_normal(&self, centre: DVec3) -> Option<Vec3> {
        // Every piece, in their order, never the near ones: it is asked only
        // when a move is refused, and the first piece that answers is the
        // face slid along (with the near pieces alone the bot's walk out of
        // Holbrook stalled, `memory-leak`).
        self.all_pieces()
            .chain(self.ship_decks())
            .find_map(|(_, b, frame, local)| {
                b.push_normal_in(
                    self.in_frame(&frame, local, centre),
                    HALF_HEIGHT,
                    BODY_RADIUS,
                )
            })
            .or_else(|| {
                self.people
                    .and_then(|p| p.push_normal(centre, HALF_HEIGHT, BODY_RADIUS))
            })
    }

    /// Whether the body centred at `centre` is in a solid.
    fn holds(&self, centre: DVec3) -> bool {
        self.pieces().any(|(_, b, frame, local)| {
            b.holds_in(
                self.in_frame(&frame, local, centre),
                HALF_HEIGHT,
                BODY_RADIUS,
            )
        }) || self
            .people
            .is_some_and(|p| p.holds(centre, HALF_HEIGHT, BODY_RADIUS))
    }

    /// The ladder a body whose feet are at the planet point `feet` takes
    /// hold of (`vehicle-yards` design 10, "The staging's ladder"), as
    /// planet points: the held place at the feet's height, the way out from
    /// the ladder to the climber, the feet's top as a radius, and the landing at the top.
    fn grip(&self, feet: DVec3) -> Option<Held> {
        self.pieces().find_map(|(_, b, frame, local)| {
            let p = self.in_frame(&frame, local, feet);
            let g = b.grip_in(p)?;
            let world = |q: Vec3| {
                let w = frame.world_f64(q);
                if local { w + self.origin.origin } else { w }
            };
            let face = (frame.x * g.face.x + frame.z * g.face.y).normalize_or_zero();
            Some(Held {
                hold: world(Vec3::new(g.hold.x, p.y, g.hold.y)),
                face,
                top: world(Vec3::new(g.hold.x, g.top, g.hold.y)).length(),
                landing: world(Vec3::new(g.landing.x, g.top, g.landing.y)),
            })
        })
    }

    /// The lowest solid underside over the body, a radius.
    fn ceiling(&self, centre: DVec3) -> Option<f32> {
        self.pieces()
            .filter_map(|(_, b, frame, local)| {
                let p = self.in_frame(&frame, local, centre);
                b.ceiling_in(p, BODY_RADIUS)
                    .map(|y| self.radius_of(&frame, local, Vec3::new(p.x, y, p.z)) as f32)
            })
            .min_by(f32::total_cmp)
    }
}

/// One tick on a ladder (`vehicle-yards` design 10, "The staging's
/// ladder"), or taking hold of one: `true` where the ladder placed the body
/// this tick (held, climbing, or starting the step off at the top), and the
/// walk's own step is skipped. Moving along the ladder's way in (toward
/// the face it stands against) climbs, along its way out climbs down: so a
/// walker on the ground facing it walks up it, and one on the landing
/// walking out over it goes down it. Space lets go, or within a body's
/// height of the top steps off onto the landing.
#[allow(clippy::too_many_arguments)]
fn ladder_step(
    o: &SimOrigin,
    state: &mut WalkingState,
    terrain: &PlanetContact,
    meets: Meets,
    config: &WalkingConfig,
    can_climb_out: bool,
    dt: f32,
    position: &mut Vec3,
    ground: &mut GroundState,
) -> bool {
    let from = ground.previous;
    let up = o.up_at(from);
    let feet = world_point(o, from) - up.as_dvec3() * f64::from(HALF_HEIGHT + CONTACT_SKIN);
    let Some(held) = meets.grip(feet) else {
        state.ladder = false;
        return false;
    };
    let heading = tangent_heading(state.heading, up);
    // Plus when the heading points at the ladder.
    let toward = heading.dot(-held.face);
    let way = if toward.abs() < 0.2 {
        0.0
    } else {
        state.axes.y * toward.signum()
    };
    let feet_r = feet.length();
    if !state.ladder {
        let up_it = way > 0.0 && toward >= LADDER_FACING && feet_r < held.top - 0.05;
        let down_it = way < 0.0 && -toward >= LADDER_FACING && feet_r >= held.top - 0.1;
        if !(up_it || down_it) {
            return false;
        }
        state.ladder = true;
    }
    let skin = f64::from(HALF_HEIGHT + CONTACT_SKIN);
    let to_local = |w: DVec3| o.to_local(pbd_core::world_frame::WorldPos::new(o.frame, w));
    let near_top = feet_r >= held.top - f64::from(2.0 * HALF_HEIGHT);
    let top_out = |state: &mut WalkingState, position: &mut Vec3, ground: &mut GroundState| {
        state.ladder = false;
        state.climb = Some(Climb {
            from: *position,
            to: to_local(held.landing.normalize() * (held.landing.length() + skin)),
            t: 0.0,
        });
        ground.previous = *position;
        ground.grounded = false;
        ground.on = None;
        ground.on_deck = None;
    };
    if state.jump_held {
        if near_top && can_climb_out {
            top_out(state, position, ground);
            return true;
        }
        // Let go.
        state.ladder = false;
        return false;
    }
    let mut rise = f64::from(way * LADDER_CLIMB_MPS * dt);
    // A winded climber hangs on and cannot climb (`survival-mode` design 12).
    if !can_climb_out {
        rise = rise.min(0.0);
    }
    let mut next = (feet_r + rise).min(held.top);
    if rise < 0.0 {
        // Down onto whatever is under the ladder: the ground, a floor, the
        // dock's floor under water; there the climber stands.
        let at = held.hold.normalize() * (next + skin);
        let support = f64::from(footprint_in(terrain, meets, at, config.step_height).support);
        if next <= support + 0.02 {
            state.ladder = false;
            next = support;
            *position = to_local(held.hold.normalize() * (next + skin));
            ground.previous = *position;
            ground.grounded = true;
            ground.on = None;
            ground.on_deck = None;
            ground.drift = Vec3::ZERO;
            return true;
        }
    }
    *position = to_local(held.hold.normalize() * (next + skin));
    if rise > 0.0 && next >= held.top - 0.02 {
        top_out(state, position, ground);
        return true;
    }
    ground.previous = *position;
    // Held: never falling, so no fall is counted from a ladder.
    ground.grounded = true;
    ground.on = None;
    ground.on_deck = None;
    ground.drift = Vec3::ZERO;
    true
}

/// A ladder held ([`Meets::grip`]): planet points in f64, and the way out
/// from the ladder to the climber (a world direction).
#[derive(Clone, Copy, Debug)]
struct Held {
    /// Where the feet are held, at their own height.
    hold: DVec3,
    face: Vec3,
    /// The feet's highest radius on it.
    top: f64,
    /// Where the feet step off at the top.
    landing: DVec3,
}

/// A local point as a planet point in f64, for a query that is answered in
/// f64 (`Meets`, the footprint).
fn world_point(o: &SimOrigin, local: Vec3) -> DVec3 {
    o.to_world(local).pos
}

#[derive(Resource, Clone, Copy)]
pub struct WalkingConfig {
    pub start_walking: bool,
    /// Start a new world's walker exactly at the spawn direction, not at the
    /// ground the start search finds near it: a capture's `--at`.
    pub exact_start: bool,
    /// Metres over the ground a start may stand on a town's floor: a
    /// capture's `--up`, so a shot can stand upstairs in a house. Zero, the
    /// default, is the ground.
    pub start_up_m: f32,
    /// Where a LOADED world puts the walker.
    ///
    /// The spawn rule finds land near a direction and steps four metres off
    /// the trunk, which is right for a new world and wrong for a save: a
    /// player who logged off in a cave, on a ledge or in the sea expects to
    /// come back THERE, and the spawn rule would put them on the surface
    /// nearby. Absent is a new world.
    pub restored: Option<RestoredPose>,
    /// The look pitch a walker starts with when nothing is restored, radians.
    /// A capture that digs along the look sets it; a fresh game looks level.
    pub pitch: f32,
    /// The turn to the right of the default heading a walker starts with when
    /// nothing is restored, radians. The default heading is the pole's east.
    pub yaw: f32,
    /// A steady turn to the right, radians a second: a MEASUREMENT instrument
    /// (`cloud-ghosting`), so a capture can photograph what a turning view
    /// leaves behind a silhouette. Zero, the default, is no turn.
    pub turn: f32,
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub jump_speed: f32,
    pub step_height: f32,
    /// Auto step (`player-settings`): a grounded walker walks up a rise of
    /// up to `step_height`, one terrain layer, without a key. Off, it walks
    /// up only a stair's rise, [`MANUAL_STEP_M`], and a layer needs a jump.
    /// How far up a floor is looked for stays `step_height` either way.
    pub auto_step: bool,
    /// Height above the feet that decides the body is in water, in metres.
    pub water_body_check_height: f32,
    /// Speed multiplier while the body is in water.
    pub water_movement_mult: f32,
    /// Gravity multiplier while the body is in water.
    pub water_gravity_mult: f32,
    /// Exponential damping on the radial velocity in water, per second.
    pub water_drag_per_s: f32,
    /// Upward acceleration while the swim control is held, in m/s^2.
    pub water_swim_force: f32,
    /// Ceiling on the swim ascent, in m/s.
    pub water_swim_max_rise: f32,
    /// Multiplier on a jump taken from the seabed with the body in water.
    pub water_submerged_jump_mult: f32,
    /// Water up to this deep over the feet is waded, not swum: a grounded
    /// walker in it jumps at full strength and the water does not drag the
    /// jump down (owner, 2026-11-15: "I should be able to jump full strength
    /// if I'm wading in water - shallow depth of 1"), then on 2026-11-16:
    /// "change jumpable water height to 2 blocks instead of 1"). Up to this
    /// depth the walker stands on the bed and jumps at full strength even with
    /// its eyes under; deeper is swum. In metres.
    pub water_wade_depth: f32,
    /// Auto-climb out of the water (`swimming` 4; owner, 2026-11-16:
    /// "introduce auto climb when in water and trying to climb up a ledge of
    /// 1 or 2 blocks"): the most a ledge's top may stand over the water
    /// surface for a walker in water pressing into it to climb onto it. Two
    /// layers, plus the sea sheet's half metre under its layer top and a
    /// skin. In metres. The climb follows [`Self::auto_step`].
    pub water_climb_m: f32,
    /// The same for a walker standing on the bed, measured over its feet: two
    /// layers and a skin, so a bank whose top is at the surface of a two-layer
    /// shallow climbs. In metres.
    pub water_climb_wade_m: f32,
    /// The most the feet may be under the ledge's top: deeper, a swimmer
    /// swims up first. In metres.
    pub water_climb_reach_m: f32,
    /// How squarely the heading must point into the face, as the cosine of
    /// the angle between them: 0.7 is within about 45 degrees, so swimming
    /// along a bank, whose hex faces meet it at 30 degrees, does not climb.
    pub water_climb_facing: f32,
    /// How long a climb takes, in seconds.
    pub water_climb_secs: f32,
    /// How far forward of where the face stopped it the climb stands the
    /// walker, in metres: past the face by more than the body's radius.
    pub water_climb_forward_m: f32,
}

/// Exactly where a save left the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RestoredPose {
    pub position: Vec3,
    pub heading: Vec3,
    pub pitch: f32,
}

impl Default for WalkingConfig {
    fn default() -> Self {
        Self {
            start_walking: true,
            exact_start: false,
            start_up_m: 0.0,
            restored: None,
            pitch: 0.0,
            yaw: 0.0,
            turn: 0.0,
            walk_speed: 8.0,
            sprint_speed: 14.0,
            jump_speed: 12.0,
            // One terrain cell plus the contact skin: Tenebris walks up one
            // block, and a step it cannot climb is a wall. The cave mouth rule
            // asks the same constant, so a doorway the count offers is a
            // doorway this walker can take.
            step_height: crate::planet::column::STEP_M,
            auto_step: true,
            // Tenebris's water block, measured off its lod.yaml. The feel these
            // make: hold the jump control to rise at about 4.2 m/s, release it
            // and sink at about 2.5 m/s, both being the terminal speeds of
            // `v' = (v - g_w dt) e^{-k dt}`. There is no buoyancy and nowhere
            // to hover, which is the reference's design and not an omission.
            water_body_check_height: 0.50,
            water_movement_mult: 0.50,
            water_gravity_mult: 0.30,
            water_drag_per_s: 3.0,
            water_swim_force: 20.0,
            water_swim_max_rise: 14.0,
            water_submerged_jump_mult: 0.30,
            // Two terrain layers of water, plus a skin for the waves and the
            // sheet's offset.
            water_wade_depth: 2.0 * crate::planet::column::STEP_M + 0.1,
            water_climb_m: 2.0 * crate::planet::column::STEP_M + 0.6,
            water_climb_wade_m: 2.0 * crate::planet::column::STEP_M + 0.1,
            water_climb_reach_m: 4.5,
            water_climb_facing: 0.7,
            water_climb_secs: 0.4,
            water_climb_forward_m: 0.8,
        }
    }
}

#[derive(Resource, Clone, Copy, Default)]
pub struct WalkingReadout {
    pub active: bool,
    /// Whether the walker has the pointer. Anything the player aims has to
    /// ask: a shovel that swings while the cursor is free swings through
    /// whatever the cursor was over, which is a menu button or another
    /// window.
    pub captured: bool,
    pub grounded: bool,
    pub sprinting: bool,
    pub speed: f32,
    pub altitude: f32,
    pub latitude_deg: f32,
    pub longitude_deg: f32,
}

#[derive(Component)]
pub struct Walker;

#[derive(Component)]
pub struct WalkingCamera;

#[derive(Component)]
pub struct GroundState {
    pub previous: Vec3,
    pub grounded: bool,
    /// The piece whose floor holds the feet, where a piece's floor and not
    /// the terrain holds them.
    pub on: Option<Piece>,
    /// A way along the ground the walker is carried with while its feet are
    /// off it, m/s: kept while it is in the air or the water, and gone when
    /// it lands: a ship's deck's way, kept by a walker who stepped off it.
    pub drift: Vec3,
    /// Where the feet are on the ship's deck it rides, in the deck's frame
    /// (`vehicle-yards` 11.4, as the cog's was): the body stands over them
    /// along the planet's up, however the deck heels, and the place is kept
    /// in the deck's small numbers.
    pub on_deck: Option<Vec3>,
}

/// A cap on the walker's pace (`land-transport` design 11): a hand cart in
/// hand holds it to the cart's own speed on the ground under its wheels,
/// and the seat of a horse cart holds it at nought. `None` is the walker's
/// own pace; nothing else changes how the walker moves.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub cap_mps: Option<f32>,
}

#[derive(Resource)]
pub struct WalkingState {
    pub active: bool,
    pub captured: bool,
    /// A capture script is driving the keys. Pointer capture normally follows
    /// the window's focus, and a headless window never reports any, so without
    /// this a scripted walker stands still for the whole run.
    pub scripted: bool,
    axes: Vec2,
    sprinting: bool,
    /// The jump control on this frame's edge: a standing jump takes it once.
    jump: bool,
    /// The jump control HELD, which is what a swimmer rises on. A ground jump
    /// is an impulse and an edge; a swim thrust is an acceleration and needs
    /// to know the control is still down.
    jump_held: bool,
    /// A jump taken from the ground in wading water is still rising
    /// (`swimming` 6): it rises at full strength, with land gravity and no
    /// drag. Any other rise in water is swimming.
    wade_jump: bool,
    /// Stood on the bed of wading water that is over the eyes (1.6-2.1 m,
    /// two layers): the body treads, rising head out, until it stands head
    /// out again, leaves the water, or the bed under it falls past wading
    /// depth (survival run 14: a player stood at a lake's edge to drink
    /// drowned in place, grounded with the eyes under, never swimming).
    treading: bool,
    heading: Vec3,
    up: Vec3,
    pitch: f32,
    spawn_direction: Vec3,
    body: Entity,
    /// A climb out of the water under way (`swimming` 4).
    climb: Option<Climb>,
    /// On a ladder (`vehicle-yards` design 10, "The staging's ladder"):
    /// held to it, climbing as the walk keys press toward or away from it.
    ladder: bool,
}

/// How fast a climber goes up or down a ladder, m/s.
const LADDER_CLIMB_MPS: f32 = 1.6;
/// How squarely the heading must point at a ladder to take hold of it from
/// the ground or the water, as a cosine (about 60 degrees).
const LADDER_FACING: f32 = 0.5;

/// A climb out of the water onto a ledge (`swimming` 4): the body rises to
/// stand on the ledge, then steps forward onto it, eased, over
/// [`WalkingConfig::water_climb_secs`]. Planet-local centres.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Climb {
    from: Vec3,
    to: Vec3,
    /// How far along, 0 to 1.
    t: f32,
}

impl Climb {
    /// The share of the climb spent rising before the step forward starts.
    const RISE: f32 = 0.6;

    /// Where the body's centre is at `t`: the rise first, straight up from
    /// where it started, then forward onto the ledge at the ledge's height,
    /// so the feet are over the top before they cross the face.
    /// `from` and `to` are local (`world-frames`), and so is the answer:
    /// the radii and the turn are taken in f64 from the origin.
    fn at(&self, o: &SimOrigin, t: f32) -> Vec3 {
        let ease = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let rise = ease(t / Self::RISE) as f64;
        let along = ease((t - Self::RISE) / (1.0 - Self::RISE)) as f64;
        let (from, to) = (o.to_world(self.from).pos, o.to_world(self.to).pos);
        let radius = from.length() + (to.length() - from.length()) * rise;
        o.at(from.normalize().lerp(to.normalize(), along), radius)
    }
}

impl WalkingState {
    /// Whether the walker is on a ladder (`vehicle-yards` design 10).
    pub fn on_ladder(&self) -> bool {
        self.ladder
    }

    /// Take the look from a camera rotation: its forward becomes the tangent
    /// heading and the pitch off it, clamped as any look is.
    fn look_along(&mut self, view: Quat, up: Vec3) {
        let forward = view * Vec3::NEG_Z;
        self.heading = tangent_heading(forward, up);
        self.pitch = forward
            .dot(up)
            .clamp(-1.0, 1.0)
            .asin()
            .clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Where the player is looking: the tangent heading and the pitch off it.
    /// What an autosave writes, and the only thing outside this module that
    /// needs the view's two halves apart.
    pub fn view(&self) -> (Vec3, f32) {
        (self.heading, self.pitch)
    }

    /// The move keys this frame, as the walker reads them: x to the right,
    /// y forward, each -1..1. A horse cart's seat drives by them
    /// (`land-transport` design 11), so they rebind with the walker's.
    pub fn move_axes(&self) -> Vec2 {
        self.axes
    }

    /// Turn the look about up by `angle` (left is positive): the seat of a
    /// turning cart carries the rider's view round with it. The mouse look
    /// is still the raw displacement on top.
    pub fn turn_with(&mut self, angle: f32) {
        if angle.is_finite() && angle != 0.0 {
            self.heading = tangent_heading(
                Quat::from_axis_angle(self.up, angle) * self.heading,
                self.up,
            );
        }
    }

    /// Where [`respawn`] puts the walker: the direction this world's walker
    /// started from (for a restored world, where its pose was).
    pub fn spawn_direction(&self) -> Vec3 {
        self.spawn_direction
    }

    /// Point the walker at `target` while standing on `up`. The capture
    /// scripts need it; gameplay turns with the mouse.
    pub fn face(&mut self, up: Vec3, target: Vec3) {
        self.up = up.normalize_or(Vec3::Y);
        self.heading = tangent_heading(target, self.up);
        self.pitch = 0.0;
    }

    /// Turn the look along `toward`, heading and pitch, as a mouse would
    /// turn it: the capture scripts' aim (`--pick-fruit`); gameplay turns
    /// with the mouse.
    pub fn look_toward(&mut self, toward: Vec3) {
        let Some(toward) = toward.try_normalize() else {
            return;
        };
        self.heading = tangent_heading(toward, self.up);
        self.pitch = toward
            .dot(self.up)
            .clamp(-1.0, 1.0)
            .asin()
            .clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// The up the look turns about: the origin's `up_at` the body, carried
    /// from the last frame the walker read the look.
    pub fn up(&self) -> Vec3 {
        self.up
    }

    /// Set the look outright, heading (taken onto the tangent plane) and
    /// pitch (clamped as any look is): the talk's turn to frame a
    /// townsperson (`townsfolk` design 37a, framing), while a panel holds
    /// the pointer and no mouse is read.
    pub fn set_look(&mut self, heading: Vec3, pitch: f32) {
        if heading.is_finite() && pitch.is_finite() {
            self.heading = tangent_heading(heading, self.up);
            self.pitch = pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        }
    }

    fn transport_up(&mut self, up: Vec3) {
        self.heading = Quat::from_rotation_arc(self.up, up) * self.heading;
        self.heading = tangent_heading(self.heading, up);
        self.up = up;
    }

    fn rotation(&self) -> Quat {
        Transform::IDENTITY
            .looking_to(
                self.heading * self.pitch.cos() + self.up * self.pitch.sin(),
                self.up,
            )
            .rotation
    }
}

pub struct WalkingPlugin;

/// The walker's setup, which reads `WalkingConfig` once in `PostStartup`: a
/// rig that places the walker orders itself before it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WalkingSetup;

/// The walker's local positions outside its `Position` (`world-frames`):
/// the ground state's last accepted point, the camera's step history and a
/// climb in progress.
fn rebase_walker(world: &mut World, shift: Vec3) {
    for (mut ground, history) in world
        .query::<(&mut GroundState, Option<&mut StepHistory>)>()
        .iter_mut(world)
    {
        ground.previous -= shift;
        if let Some(mut h) = history {
            h.previous -= shift;
            h.current -= shift;
        }
    }
    if let Some(mut state) = world.get_resource_mut::<WalkingState>()
        && let Some(climb) = state.climb.as_mut()
    {
        climb.from -= shift;
        climb.to -= shift;
    }
}

impl Plugin for WalkingPlugin {
    fn build(&self, app: &mut App) {
        crate::sim_origin::add_rebase_hook(app, rebase_walker);
        app.init_resource::<WalkingConfig>()
            .init_resource::<Pace>()
            .init_resource::<WalkingReadout>()
            .init_resource::<SeatedEye>()
            .init_resource::<Lift>()
            .init_resource::<LookTurn>()
            .add_systems(PostStartup, setup_walking.in_set(WalkingSetup))
            .add_systems(
                RunFixedMainLoop,
                (switch_mode, read_walking_input, turn_for_capture)
                    .chain()
                    .before(FlightViewInput)
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
            .add_systems(
                PhysicsSchedule,
                (crate::ships::move_ship_decks, ride_decks, drive_walker)
                    .chain()
                    .after(PhysicsStepSystems::First)
                    .after(crate::apply_ship_controls)
                    .before(PhysicsStepSystems::BroadPhase),
            )
            .add_systems(
                PhysicsSchedule,
                resolve_ground
                    .in_set(PhysicsStepSystems::Last)
                    .before(FlightViewPostPhysics),
            )
            // After the fixed loop's physics, once a step.
            .add_systems(FixedLast, record_step)
            .add_systems(
                PostUpdate,
                follow_walker
                    .before(crate::render_origin::rebase)
                    .before(TransformSystems::Propagate)
                    .run_if(crate::world_open),
            );
    }
}

/// Metres to raise the walker this step (`place-underfoot` design 2): a
/// block placed under its own feet. Applied once in `resolve_ground` and
/// cleared; the view eases up as on an auto step.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct Lift(pub f32);

/// A scripted turn of the view while F digs a site block (owner,
/// 2026-12-04: "the camera should move to the block that is being dug"):
/// the direction to the block, from the eye, and the turn's time, s. The
/// raw mouse still applies on top; `None` leaves the look the player's.
/// The one exception to un-eased look (`building-planner`, "One rule").
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct LookTurn(pub Option<(Vec3, f32)>);

/// The look's heading and pitch after `dt` of a turn toward `toward` that
/// takes about `turn_s`: the heading turned about `up` and the pitch eased
/// by the same share, which is 95% of the way at `turn_s`.
pub fn turn_look(
    heading: Vec3,
    pitch: f32,
    up: Vec3,
    toward: Vec3,
    turn_s: f32,
    dt: f32,
) -> (Vec3, f32) {
    let Some(toward) = toward.try_normalize() else {
        return (heading, pitch);
    };
    let want_heading = tangent_heading(toward, up);
    let want_pitch = toward
        .dot(up)
        .clamp(-1.0, 1.0)
        .asin()
        .clamp(-PITCH_LIMIT, PITCH_LIMIT);
    let share = 1.0 - (-3.0 * dt / turn_s.max(1e-3)).exp();
    let angle = heading
        .cross(want_heading)
        .dot(up)
        .atan2(heading.dot(want_heading));
    let heading = tangent_heading(Quat::from_axis_angle(up, angle * share) * heading, up);
    (heading, pitch + (want_pitch - pitch) * share)
}

fn tangent_heading(forward: Vec3, up: Vec3) -> Vec3 {
    (forward - up * forward.dot(up)).normalize_or(Vec3::Y.cross(up).normalize_or(Vec3::X))
}

/// How far over its ground a saved walker may stand and be restored where
/// it was, m: more than any jump, fall or cliff of the world's own ground.
/// A save over it was written while the intro cutscene had pushed the body
/// onto a far world's ground (`intro-cutscene` design 35: Metropoline's
/// radius is 4,800 m over home's), and opens on the ground there instead:
/// moved forward, the world itself untouched.
pub const RESTORED_ALOFT_M: f32 = 1_500.0;

/// A restored walker's place: as saved, or, saved more than
/// [`RESTORED_ALOFT_M`] over its ground, stood on the ground under it.
fn put_on_ground_if_aloft(ground: &PlanetContact, saved: Vec3, up: Vec3) -> Vec3 {
    let floor = ground.sample(up).radius;
    if saved.length() - floor <= RESTORED_ALOFT_M {
        return saved;
    }
    let support = footprint(ground, up.as_dvec3() * f64::from(floor + HALF_HEIGHT)).support;
    let placed = up * (support + HALF_HEIGHT + CONTACT_SKIN);
    info!(
        "WALKER_RESTORED {:.0} m over the ground; stood on it",
        saved.length() - floor
    );
    placed
}

fn setup_walking(world: &mut World) {
    let config = *world.resource::<WalkingConfig>();
    assert!(config.walk_speed.is_finite() && config.walk_speed > 0.0);
    assert!(config.sprint_speed.is_finite() && config.sprint_speed >= config.walk_speed);
    assert!(config.jump_speed.is_finite() && config.jump_speed > 0.0);
    assert!(config.step_height.is_finite() && config.step_height >= 0.0);
    let direction = world.resource::<FlightViewConfig>().spawn_direction;
    let ground = world.resource::<PlanetContact>();
    let (position, up) = match config.restored {
        // A save says exactly where, and the ground rule is not consulted:
        // the position it holds is one the player was standing at.
        Some(pose) => {
            // The save's planet point: the origin is at the planet's centre
            // here, and moves onto the walker at the end of the setup.
            let saved = pose.position;
            let up = saved.normalize_or(direction);
            (put_on_ground_if_aloft(ground, saved, up), up)
        }
        None => {
            let sea = world
                .get_resource::<crate::sea::Sea>()
                .map_or(crate::planet::terrain::planet_radius(), |sea| sea.radius);
            let up = new_world_up(ground, sea, direction, config.exact_start);
            let support = footprint(
                ground,
                up.as_dvec3() * f64::from(ground.sample(up).radius + HALF_HEIGHT),
            )
            .support;
            (up * (support + HALF_HEIGHT + CONTACT_SKIN), up)
        }
    };
    let body = world
        .spawn((
            Name::new("Planet walker"),
            Walker,
            RigidBody::Dynamic,
            Collider::capsule(BODY_RADIUS, 2.0 * (HALF_HEIGHT - BODY_RADIUS)),
            LockedAxes::ROTATION_LOCKED,
            Mass(80.0),
            SleepingDisabled,
            Position(position),
            Rotation(Quat::from_rotation_arc(Vec3::Y, up)),
            LinearVelocity::ZERO,
            AngularVelocity::ZERO,
            Transform::from_translation(position),
            GroundState {
                previous: position,
                grounded: true,
                on: None,
                drift: Vec3::ZERO,
                on_deck: None,
            },
        ))
        .id();
    let state = WalkingState {
        active: config.start_walking,
        captured: false,
        axes: Vec2::ZERO,
        sprinting: false,
        jump: false,
        jump_held: false,
        wade_jump: false,
        treading: false,
        scripted: false,
        heading: match config.restored {
            Some(pose) => tangent_heading(pose.heading, up),
            None => tangent_heading(crate::place::heading_at_yaw(up, config.yaw), up),
        },
        up,
        pitch: config
            .restored
            .map_or(config.pitch, |pose| pose.pitch)
            .clamp(-PITCH_LIMIT, PITCH_LIMIT),
        spawn_direction: up,
        body,
        climb: None,
        ladder: false,
    };
    world.entity_mut(body).insert(StepHistory {
        previous: position,
        current: position,
    });
    // Render space, at the origin the frame starts with.
    let eye = position + up * (EYE_HEIGHT - HALF_HEIGHT);
    let eye = world
        .get_resource::<crate::planet::PlanetRenderFrame>()
        .map_or(eye, |f| crate::render_origin::render_from_physics(f, eye));
    world.spawn((
        Name::new("First-person walking camera"),
        Camera3d::default(),
        Camera {
            is_active: config.start_walking,
            ..default()
        },
        Transform::from_translation(eye).with_rotation(state.rotation()),
        WalkingCamera,
    ));
    world.insert_resource(state);
    set_active_mode(world, config.start_walking);
    // The local origin onto the walker (`world-frames`): it starts at the
    // planet's centre, where this position was computed.
    crate::sim_origin::recenter_on(world, position);
}

/// Who the player is being: on foot, in the skiff, or aboard a vehicle.
/// Exactly one camera is active and it is the view's; every system that reads
/// "the camera" reads that one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Walking,
    Flying,
    Vehicle,
}

fn set_active_mode(world: &mut World, walking: bool) {
    set_view(world, if walking { View::Walking } else { View::Flying });
}

/// Hand the player to a view: its body, its input and its camera, and nothing
/// else's.
pub fn set_view(world: &mut World, view: View) {
    let walking = view == View::Walking;
    let body = world.resource::<WalkingState>().body;
    world.resource_mut::<WalkingState>().active = walking;
    world.resource_mut::<WalkingReadout>().active = walking;
    world
        .resource_mut::<FlightInputState>()
        .set_enabled(view == View::Flying);
    if walking {
        world
            .entity_mut(body)
            .remove::<(RigidBodyDisabled, ColliderDisabled)>();
    } else {
        world
            .entity_mut(body)
            .insert((RigidBodyDisabled, ColliderDisabled));
    }
    let ships: Vec<_> = world
        .query_filtered::<Entity, With<PilotShip>>()
        .iter(world)
        .collect();
    for ship in ships {
        if view != View::Flying {
            world.entity_mut(ship).insert(ColliderDisabled);
        } else {
            world.entity_mut(ship).remove::<ColliderDisabled>();
        }
    }
    let mut camera_modes = Vec::new();
    for (entity, mut camera, walker, flight, vehicle) in world
        .query::<(
            Entity,
            &mut Camera,
            Has<WalkingCamera>,
            Has<FlightCamera>,
            Has<crate::vehicles::VehicleCamera>,
        )>()
        .iter_mut(world)
    {
        if walker {
            camera.is_active = walking;
        }
        if flight {
            camera.is_active = view == View::Flying;
        }
        if vehicle {
            camera.is_active = view == View::Vehicle;
        }
        if walker || flight || vehicle {
            camera_modes.push((entity, camera.is_active));
        }
    }
    // Bevy's automatic UI camera selection includes inactive cameras. Keep an
    // explicit default on the active view so R also hands the HUD across.
    for (entity, active) in camera_modes {
        if active {
            world.entity_mut(entity).insert(bevy::ui::IsDefaultUiCamera);
        } else {
            world
                .entity_mut(entity)
                .remove::<bevy::ui::IsDefaultUiCamera>();
        }
    }
}

/// Mode handoff is explicit and instantaneous; the existing ship entity survives.
fn switch_mode(world: &mut World) {
    // A menu holds the keyboard: swapping to flight from behind the settings
    // page is the same defect as walking off a cliff while reading it.
    if world
        .get_resource::<crate::controls::MenuOpen>()
        .is_some_and(|open| open.0)
    {
        return;
    }
    // Aboard a vehicle, R is not the way out: F is, and it is the vehicle's.
    if world
        .get_resource::<crate::vehicles::Aboard>()
        .is_some_and(|aboard| aboard.0.is_some())
    {
        return;
    }
    let Some(keys) = world.get_resource::<ButtonInput<KeyCode>>() else {
        return;
    };
    let toggle = keys.just_pressed(KeyCode::KeyR);
    // Back to spawn is a test tool, behind the DEBUG page's switch (owner,
    // 2026-11-28: "why does H teleport me?", "that shoudlnt happen").
    let debug = world
        .get_resource::<crate::settings::PlayerSettings>()
        .is_some_and(|p| p.time_controls);
    let reset = debug && keys.just_pressed(KeyCode::KeyH);
    let active = world.resource::<WalkingState>().active;
    if active && reset {
        let up = world.resource::<WalkingState>().spawn_direction;
        place_walker(world, up, None);
        let mut state = world.resource_mut::<WalkingState>();
        state.pitch = 0.0;
        state.heading = tangent_heading(Vec3::Y.cross(up), up);
    }
    if !toggle {
        return;
    }
    if active {
        let state = world.resource::<WalkingState>();
        let position = world.get::<Position>(state.body).unwrap().0;
        let rotation = state.rotation();
        let captured = state.captured;
        let eye = position
            + crate::sim_origin::origin_of(world).up_at(position) * (EYE_HEIGHT - HALF_HEIGHT);
        teleport_pilot(world, eye, rotation);
        set_active_mode(world, false);
        world
            .resource_mut::<FlightInputState>()
            .set_captured(captured);
    } else {
        let Some((position, velocity)) = world
            .query_filtered::<(&Position, &LinearVelocity), With<PilotShip>>()
            .iter(world)
            .next()
            .map(|(p, v)| (p.0, v.0))
        else {
            return;
        };
        let (rotation, captured) = {
            let input = world.resource::<FlightInputState>();
            (input.view_rotation(), input.is_captured())
        };
        // Where the ship is, in the air or over water, and the walker FALLS
        // from there. This used to stand the walker on the ground under the
        // ship, which the owner called snapping: leaving flight is the same
        // body with gravity back, as Tenebris's `toggle_fly` has it, so the
        // eye stays where the ship's was and the ground contact does the
        // rest, into the sea if that is what is under it.
        drop_walker(world, position, velocity, rotation);
        world.resource_mut::<WalkingState>().captured = captured;
        set_active_mode(world, true);
    }
}

/// Put the walker in the air with its eye at `eye`, moving at `velocity`,
/// looking along `view`, and not grounded: what leaving flight is. The body's
/// centre is the eye less the eye height, which is the inverse of where the
/// walk-to-fly handoff puts the ship.
///
/// `eye` is local (physics space, `world-frames`).
pub fn drop_walker(world: &mut World, eye: Vec3, velocity: Vec3, view: Quat) {
    let up = crate::sim_origin::origin_of(world).up_at(eye);
    let position = eye - up * (EYE_HEIGHT - HALF_HEIGHT);
    let body = world.resource::<WalkingState>().body;
    world.entity_mut(body).insert((
        Position(position),
        Rotation(Quat::from_rotation_arc(Vec3::Y, up)),
        LinearVelocity(velocity),
        AngularVelocity::ZERO,
        Transform::from_translation(position),
        GroundState {
            previous: position,
            grounded: false,
            on: None,
            drift: Vec3::ZERO,
            on_deck: None,
        },
    ));
    let mut state = world.resource_mut::<WalkingState>();
    state.transport_up(up);
    state.axes = Vec2::ZERO;
    state.jump = false;
    state.climb = None;
    state.ladder = false;
    state.look_along(view, up);
    crate::sim_origin::recenter_on(world, position);
}

/// Put the walker exactly where a loaded save says.
///
/// Not [`place_walker`], which finds the ground under a DIRECTION: that is the
/// spawn rule and it is right for a new world, where any patch of land will
/// do. A save holds a place the player was actually standing - a ledge, a
/// cave floor, the sea - and putting them on the surface near it instead is a
/// load that quietly moved them.
pub fn restore(world: &mut World, pose: RestoredPose) {
    let saved = pose.position;
    let up = saved.normalize_or(Vec3::Y);
    // The save's planet-frame point, into local space (`world-frames`): the
    // origin is moved there first, so the local point is small.
    crate::sim_origin::recenter_on_point(world, pose.position.as_dvec3());
    let position = crate::sim_origin::origin_of(world).to_local(
        pbd_core::world_frame::WorldPos::new(crate::sim_origin::HOME, pose.position.as_dvec3()),
    );
    let body = world.resource::<WalkingState>().body;
    world.entity_mut(body).insert((
        Position(position),
        Rotation(Quat::from_rotation_arc(Vec3::Y, up)),
        LinearVelocity::ZERO,
        AngularVelocity::ZERO,
        Transform::from_translation(position),
        // Not grounded: whether the feet are on anything is the ground check's
        // answer on the next tick, and claiming it here would let a player
        // loaded into mid-air jump off nothing.
        GroundState {
            previous: position,
            grounded: false,
            on: None,
            drift: Vec3::ZERO,
            on_deck: None,
        },
    ));
    let mut state = world.resource_mut::<WalkingState>();
    state.transport_up(up);
    state.heading = tangent_heading(pose.heading, up);
    state.pitch = pose.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
    state.axes = Vec2::ZERO;
    state.jump = false;
    state.climb = None;
    state.ladder = false;
    crate::sim_origin::recenter_on(world, position);
}

/// Where a new world's walker starts, from the spawn direction: the nearest
/// dry land, and on a generator with ranges (version 6 on) the nearest level
/// ground to that, a level plain (`place::level_plain`, the rule the
/// retired Kestrel's pad was found by, kept exactly; `taller-mountains`
/// decision 8, survey H4). Worlds of versions 4 and 5 keep the start they
/// had (CLAUDE.md, "Saved games survive every change").
pub fn new_world_start(ground: &PlanetContact, sea_radius: f32, direction: Vec3) -> Vec3 {
    start_for_version(
        crate::planet::terrain::generator_version(),
        ground,
        sea_radius,
        direction,
    )
}

/// [`new_world_start`] for a named generator version.
fn start_for_version(
    version: u32,
    ground: &PlanetContact,
    sea_radius: f32,
    direction: Vec3,
) -> Vec3 {
    let land = ground.find_land_near(direction).normalize();
    if version < 6 {
        return land;
    }
    ground
        .find_cap_near(land, START_SEARCH_CAPS, |centre| {
            crate::vehicles::place::level_plain(sea_radius, centre)
        })
        .map_or(land, Vec3::normalize)
}

/// How many base caps the level-ground start searches: about a kilometre
/// round the spawn at the game's 45 m caps.
const START_SEARCH_CAPS: usize = 2000;

/// Find this world's spawn again on the ground as it is now. After the planet
/// is rebuilt for another generator (`bigger-biomes` decision 8) the land a
/// new world starts on can be somewhere else.
pub fn find_spawn_again(world: &mut World) {
    // A start asked for exactly (`--at`) stays where it was asked for: the
    // search for level ground walked it kilometres off a town's lane.
    if world
        .get_resource::<WalkingConfig>()
        .is_some_and(|c| c.exact_start)
    {
        return;
    }
    let direction = world.resource::<FlightViewConfig>().spawn_direction;
    let sea = world
        .get_resource::<crate::sea::Sea>()
        .map_or(crate::planet::terrain::planet_radius(), |sea| sea.radius);
    let land = new_world_start(world.resource::<PlanetContact>(), sea, direction);
    if let Some(mut state) = world.get_resource_mut::<WalkingState>() {
        state.spawn_direction = land;
    }
}

/// Where a new world's walker stands, as a direction from the centre: the
/// level ground nearest `direction`, four metres off the cell's trunk so the
/// first view opens onto the land; or `direction` for an exact start (a
/// capture's `--at`), moved only out of a tree's crown. What a launch into a new world and a new world made
/// from the saves page share (`new-world-arrival` decision 3).
pub fn new_world_up(ground: &PlanetContact, sea_radius: f32, direction: Vec3, exact: bool) -> Vec3 {
    // An exact start keeps its place but not a tree's crown (validation
    // pass 3: a showcase's tundra `at` stood the player in a crown): every
    // start takes the same open-ground rule.
    if exact {
        return open_ground_near(ground, sea_radius, direction);
    }
    let center = new_world_start(ground, sea_radius, direction);
    // Cosmetic trunks occupy cell centers. Start four metres beside the
    // trunk, still safely inside this cap.
    let beside = (center * ground.sample(center).radius
        + tangent_heading(Vec3::Y.cross(center), center) * 4.0)
        .normalize();
    open_ground_near(ground, sea_radius, beside)
}

/// How far a start keeps from any trunk, metres: a conifer's lowest
/// boughs reach about five metres out (the tundra start, overnight pass 2).
pub const CROWN_CLEAR_M: f32 = 6.5;

/// How far the nearest trunk stands from `direction`, metres, up to
/// [`CROWN_CLEAR_M`] (that when none is nearer). Read from the drawn fine
/// records where the tier is resident (`ground`), else from the generator
/// (each cell's tree roll and surface word); a new world has no felled
/// trees.
pub fn trunk_clearance(ground: Option<&PlanetContact>, direction: Vec3) -> f32 {
    use pbd_core::cell_key;
    let direction = direction.normalize();
    let Some(key) = pbd_core::roads::nearest_key(direction) else {
        return CROWN_CLEAR_M;
    };
    let table = &crate::planet::terrain_config().trees;
    let radius = crate::planet::terrain_config().radius_m;
    // Three rings of cells cover the reach at 2.8 m tiles.
    let mut cells = vec![key];
    for _ in 0..3 {
        let next: Vec<u32> = cells
            .iter()
            .flat_map(|&k| pbd_core::roads::neighbours(k))
            .collect();
        cells.extend(next);
        cells.sort_unstable();
        cells.dedup();
    }
    let mut nearest = CROWN_CLEAR_M;
    for k in cells {
        let (Some(a), Some(d)) = (cell_key::unpack(k), cell_key::key_direction(k)) else {
            continue;
        };
        let off = d.angle_between(direction) * radius;
        if off >= nearest {
            continue;
        }
        let grows = match ground.and_then(|g| g.finest_record(d)) {
            Some(r) if r.key() == k => {
                pbd_core::flora::grows_tree(table, r.spare[0], r.metadata[1])
            }
            _ => {
                let word = crate::planet::terrain::surface_code(
                    d,
                    crate::planet::terrain::surface_height(d),
                );
                // An edge cell is reached from more than one face; its roll
                // is the face the record was built from, so any counts.
                cell_key::addresses(a)
                    .into_iter()
                    .any(|at| pbd_core::flora::grows_tree(table, cell_key::old_hash(at), word))
            }
        };
        if grows {
            nearest = off;
        }
    }
    nearest
}

/// Whether a tree's trunk stands within [`CROWN_CLEAR_M`] of `direction`,
/// so its crown would hang over a player stood there.
pub fn tree_near(ground: Option<&PlanetContact>, direction: Vec3) -> bool {
    trunk_clearance(ground, direction) < CROWN_CLEAR_M
}

/// The open ground nearest `up`: `up` itself when no trunk stands within
/// [`CROWN_CLEAR_M`], else the first dry point on rings three metres apart
/// (out to 60 m) with none; in a forest too close for that, the dry point
/// furthest from any trunk. A start in a tree's crown is a spawn bug, not a
/// look (`survival-mode`, overnight pass 2).
pub fn open_ground_near(ground: &PlanetContact, sea_radius: f32, up: Vec3) -> Vec3 {
    let up = up.normalize();
    let here = trunk_clearance(Some(ground), up);
    if here >= CROWN_CLEAR_M {
        info!("SPAWN_OPEN kept: no trunk within {CROWN_CLEAR_M} m");
        return up;
    }
    let radius = crate::planet::terrain_config().radius_m;
    let east = tangent_heading(Vec3::Y.cross(up), up);
    let north = up.cross(east);
    let mut best = (here, up, 0);
    for ring in 1..=20 {
        let r = ring as f32 * 3.0 / radius;
        let bearings = 6 * ring;
        for k in 0..bearings {
            let a = k as f32 / bearings as f32 * std::f32::consts::TAU;
            let d = (up + (east * a.cos() + north * a.sin()) * r).normalize();
            if ground.sample(d).radius <= sea_radius + 0.5 {
                continue;
            }
            let clear = trunk_clearance(Some(ground), d);
            if clear >= CROWN_CLEAR_M {
                info!("SPAWN_OPEN moved {} m off a tree's crown", ring * 3);
                return d;
            }
            if clear > best.0 + 0.5 {
                best = (clear, d, ring * 3);
            }
        }
    }
    info!(
        "SPAWN_OPEN moved {} m to the clearest ground: nearest trunk {:.1} m (was {here:.1} m)",
        best.2, best.0
    );
    best.1
}

/// Stand the walker at a NEW world's spawn round `direction` (the launch's
/// spawn direction), and make that this world's spawn for the reset key. Not
/// the last world's: its spawn direction is where its player was standing
/// when it was opened (`new-world-arrival`).
pub fn arrive_new(world: &mut World, direction: Vec3) {
    let exact = world
        .get_resource::<WalkingConfig>()
        .is_some_and(|c| c.exact_start);
    let sea = world
        .get_resource::<crate::sea::Sea>()
        .map_or(crate::planet::terrain::planet_radius(), |sea| sea.radius);
    let mut up = new_world_up(world.resource::<PlanetContact>(), sea, direction, exact);
    // A new Survival world starts near fresh water (`survival-mode` design
    // 15): its first arrival only, so no spawn a world has had ever moves.
    let survival = world
        .get_resource::<crate::saves::WorldSave>()
        .is_some_and(|save| save.mode().is_survival());
    if survival && !exact {
        up = survival_start(world.resource::<PlanetContact>(), sea, up);
        up = open_ground_near(world.resource::<PlanetContact>(), sea, up);
    }
    world.resource_mut::<WalkingState>().spawn_direction = up;
    place_walker(world, up, None);
}

/// A new Survival world's start from today's `start`: near fresh water
/// where any lies within reach (`survival::places::start_near_fresh_water`).
pub fn survival_start(ground: &PlanetContact, sea_radius: f32, start: Vec3) -> Vec3 {
    let cfg = crate::planet::terrain_config();
    let found = crate::survival::places::start_near_fresh_water(
        start,
        cfg.radius_m,
        |d| pbd_core::planet_gen::fresh_water_at(cfg, d),
        |d| new_world_up(ground, sea_radius, d, false),
        |d| ground.find_land_near(d),
    );
    if found != start {
        info!("SURVIVAL_START moved near fresh water");
    }
    found
}

/// Put the walker on the nearest dry land to `direction` (body-local),
/// keeping its heading: where a player loaded at a retired craft over the sea
/// is put (`retire-tern` decision 2), by the start search's own rule
/// (`PlanetContact::find_land_near`).
pub fn put_ashore(world: &mut World, direction: Vec3) {
    let land = world
        .resource::<PlanetContact>()
        .find_land_near(direction)
        .normalize();
    place_walker(world, land, None);
}

/// Put the walker back at this world's spawn, which is what a NEW world and
/// the reset key both want.
pub fn respawn(world: &mut World) {
    let up = world.resource::<WalkingState>().spawn_direction;
    place_walker(world, up, None);
}

fn place_walker(world: &mut World, up: Vec3, view: Option<Quat>) {
    let terrain = world.resource::<PlanetContact>();
    let sheet = planet_radius()
        - world
            .resource::<crate::config::WaterSettings>()
            .depth_offset_m;
    // Clear the whole footprint when a handoff lands beside a raised terrace.
    // Over water the walker arrives floating at the sheet rather than standing
    // on the seabed, and is not grounded: the swim model takes it from there.
    let reach = world
        .get_resource::<WalkingConfig>()
        .map_or(0.0, |c| c.start_up_m);
    let Footprint { support, water, .. } = footprint_in(
        terrain,
        Meets::of(world),
        up.as_dvec3() * f64::from(terrain.sample(up).floor_radius + HALF_HEIGHT),
        reach,
    );
    let floating = water && support < sheet;
    let feet = if floating {
        sheet
    } else {
        support + CONTACT_SKIN
    };
    let radius = feet as f64 + HALF_HEIGHT as f64;
    crate::sim_origin::recenter_on_point(world, up.as_dvec3() * radius);
    let position = crate::sim_origin::origin_of(world).at(up.as_dvec3(), radius);
    let body = world.resource::<WalkingState>().body;
    world.entity_mut(body).insert((
        Position(position),
        Rotation(Quat::from_rotation_arc(Vec3::Y, up)),
        LinearVelocity::ZERO,
        AngularVelocity::ZERO,
        Transform::from_translation(position),
        GroundState {
            previous: position,
            grounded: !floating,
            on: None,
            drift: Vec3::ZERO,
            on_deck: None,
        },
    ));
    let mut state = world.resource_mut::<WalkingState>();
    state.transport_up(up);
    state.axes = Vec2::ZERO;
    state.jump = false;
    state.climb = None;
    state.ladder = false;
    if let Some(view) = view {
        state.look_along(view, up);
    }
    crate::sim_origin::recenter_on(world, position);
}

/// The capture's steady turn (`WalkingConfig::turn`), about the walker's up.
fn turn_for_capture(config: Res<WalkingConfig>, time: Res<Time>, mut state: ResMut<WalkingState>) {
    if !state.active || config.turn == 0.0 {
        return;
    }
    let angle = config.turn * time.delta_secs();
    if angle.is_finite() {
        state.heading = Quat::from_axis_angle(state.up, -angle) * state.heading;
    }
}

/// The eye of a player sat on a seat or lain on a bed (`furniture` design
/// 6): a planet point (f64) the camera is put at instead of the walker's
/// eye. While it is set the walker reads no movement; the look stays free.
/// The body is not moved, so nothing about the walker's physics changes.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq)]
pub struct SeatedEye(pub Option<bevy::math::DVec3>);

#[allow(clippy::too_many_arguments)]
fn read_walking_input(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    buttons: Option<Res<ButtonInput<MouseButton>>>,
    mouse: Option<Res<AccumulatedMouseMotion>>,
    mut pointer: crate::controls::Pointer,
    mut state: ResMut<WalkingState>,
    walkers: Query<&Position, With<Walker>>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    space: crate::SimSpace,
    view: Option<Res<crate::build_view::BuildView>>,
    seated: Option<Res<SeatedEye>>,
    // The view's turn to a block F digs (`building-planner`, "One rule").
    (look_turn, time): (Option<Res<LookTurn>>, Option<Res<Time>>),
) {
    if !state.active {
        return;
    }
    let Some(keys) = keys else { return };
    let look_turn = look_turn.as_deref().copied();
    let dt = time.as_deref().map_or(0.0, |t| t.delta_secs());
    // Architecture mode (`player-building` design B9) holds the pointer as a
    // menu does, and the walker reads nothing under it: its pose is kept
    // exactly for the camera to come back to.
    let building = view.as_deref().is_some_and(|v| v.on);
    // A menu is a second claimant on the pointer. While it holds it the walker
    // reads nothing - not the look, not the keys, and above all not the click
    // that presses a button, which would otherwise grab the mouse on its way
    // through to the world. `Escape` is the menu's key now and is consumed
    // before this system runs, so there is no arm for it here.
    let menu_open = pointer.held_by(building, &mut state.captured);
    if !menu_open && buttons.is_some_and(|b| b.just_pressed(MouseButton::Left)) {
        state.captured = true;
    }
    if state.scripted {
        state.captured = true;
    }
    if let Ok((window, mut cursor)) = windows.single_mut() {
        if !window.focused && !state.scripted {
            state.captured = false;
        }
        // A scripted run (a bot, a capture) turns the look by injected
        // motion, not the mouse: the owner's pointer stays free, so the
        // machine can be used while it plays.
        cursor.visible = !state.captured || state.scripted;
        cursor.grab_mode = if state.captured && !state.scripted {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
    }
    state.axes = Vec2::ZERO;
    state.sprinting = false;
    if !state.captured || building {
        state.jump = false;
        state.jump_held = false;
        return;
    }
    if let Ok(position) = walkers.single() {
        state.transport_up(space.origin().up_at(position.0));
    }
    if let Some((toward, turn_s)) = look_turn.and_then(|t| t.0) {
        let (heading, pitch) = turn_look(state.heading, state.pitch, state.up, toward, turn_s, dt);
        state.heading = heading;
        state.pitch = pitch;
    }
    let delta = mouse.map_or(Vec2::ZERO, |m| m.delta);
    if delta.is_finite() {
        state.heading =
            Quat::from_axis_angle(state.up, -delta.x * MOUSE_LOOK_SENSITIVITY) * state.heading;
        state.pitch =
            (state.pitch - delta.y * MOUSE_LOOK_SENSITIVITY).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }
    let axis = |positive, negative| {
        i32::from(keys.pressed(positive)) as f32 - i32::from(keys.pressed(negative)) as f32
    };
    state.axes = Vec2::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        axis(KeyCode::KeyW, KeyCode::KeyS),
    )
    .clamp_length_max(1.0);
    // MEASUREMENT (`movement-smoothness` design 9.1): `PBD_WALK_AXIS_SCALE=<s>`
    // scales a scripted walk's stick, so `--walk-distance` can walk at 1 m/s
    // (0.125 of the 8 m/s walk) to measure a slow walk's steps.
    if state.scripted
        && let Some(scale) = walk_axis_scale()
    {
        state.axes *= scale;
    }
    state.sprinting = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    // Keep a jump press until a physics tick consumes it, even at >60 render FPS.
    state.jump |= keys.just_pressed(KeyCode::Space);
    state.jump_held = keys.pressed(KeyCode::Space);
    // Seated or lying: the keys get the player up (`furniture` design 6)
    // and move nothing.
    if seated.is_some_and(|s| s.0.is_some()) {
        state.axes = Vec2::ZERO;
        state.sprinting = false;
        state.jump = false;
        state.jump_held = false;
    }
}

fn walk_axis_scale() -> Option<f32> {
    static SCALE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *SCALE.get_or_init(|| {
        std::env::var("PBD_WALK_AXIS_SCALE")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|s| s.is_finite() && *s > 0.0 && *s <= 1.0)
    })
}

/// Carry a walker a ship's deck holds by the deck's own motion over the
/// tick (`vehicle-yards` 11.4, the cog's `sail-the-cog` design 6): its place
/// on the deck and its heading kept, and the place its sweep starts from
/// with it.
fn ride_decks(
    decks: Option<ResMut<crate::ships::ShipDecks>>,
    mut state: ResMut<WalkingState>,
    mut walkers: Query<(&mut Position, &mut GroundState), With<Walker>>,
    space: crate::SimSpace,
) {
    let Some(mut decks) = decks else {
        return;
    };
    decks.carrying = None;
    if !state.active {
        return;
    }
    let o = space.origin();
    for (mut position, mut ground) in &mut walkers {
        let Some(Piece::Ship(ship)) = ground.on else {
            continue;
        };
        let Some(deck) = decks.at(ship).map(|d| d.motion) else {
            continue;
        };
        decks.carrying = Some(ship);
        // The feet go with the deck; the body stands over them along the
        // planet's up, so a deck that heels does not tip the walker with it.
        // The deck's frames are local, so the carry is in small numbers.
        let lift = HALF_HEIGHT + CONTACT_SKIN;
        let local = ground
            .on_deck
            .unwrap_or_else(|| deck.then.local(position.0 - o.up_at(position.0) * lift));
        let on_deck_at = deck.now.world(local);
        position.0 = on_deck_at + o.up_at(on_deck_at) * lift;
        ground.previous = position.0;
        ground.on_deck = Some(local);
        state.heading = deck.carry_dir(state.heading);
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn drive_walker(
    mut state: ResMut<WalkingState>,
    config: Res<WalkingConfig>,
    scene: Res<CelestialScene>,
    frame: Res<PhysicsFrame>,
    sea: Sea,
    time: Res<Time>,
    mut walkers: ParamSet<(
        Query<
            (
                &Position,
                &mut LinearVelocity,
                &mut Rotation,
                &mut GroundState,
            ),
            With<Walker>,
        >,
        Query<Forces, With<Walker>>,
    )>,
    meals: Option<Res<crate::kitchen::MealEffects>>,
    roads: Option<Res<crate::roads::RoadPieces>>,
    pace: Option<Res<Pace>>,
    space: crate::SimSpace,
    survival: (
        Option<Res<crate::survival::WalkerLimits>>,
        Option<ResMut<crate::survival::Activity>>,
    ),
) {
    let o = space.origin();
    // Survival (`survival-mode` task 4.9): winded, passed out and dazed
    // limit the walker; what it does is reported for the stamina rule.
    let (limits, mut activity) = survival;
    let limits = limits.as_deref().copied().unwrap_or_default();
    if !limits.control.controls {
        state.axes = Vec2::ZERO;
        state.jump = false;
        state.jump_held = false;
        state.sprinting = false;
    }
    if !limits.can_sprint() {
        state.sprinting = false;
    }
    // Stride (`cooking` design S5): sprinting and swimming are faster while
    // it runs; walking is not.
    let stride = meals.as_deref().map_or(1.0, |m| m.stride);
    if !state.active {
        return;
    }
    // A climb out of the water (`swimming` 4) places the body itself: the
    // motor and gravity stand down, and nothing is carried in or left over.
    if state.climb.is_some() {
        for (_, mut velocity, _, _) in &mut walkers.p0() {
            velocity.0 = Vec3::ZERO;
        }
        state.jump = false;
        return;
    }
    // Forces already writes LinearVelocity and reads Rotation internally. Keep
    // direct motor changes in a separate borrow to avoid overlapping ECS access.
    let dt = time.delta_secs();
    let mut submerged = false;
    for (position, mut velocity, mut rotation, mut ground) in &mut walkers.p0() {
        let position = position.0;
        pbd_core::world_frame::check_local("walker", position);
        let up = o.up_at(position);
        state.transport_up(up);
        let right = state.heading.cross(up).normalize();
        let wet = sea.state(&config, o.query_point(position));
        // Fully submerged is never grounded, even standing on the seabed: it
        // is what makes a swimmer always take gravity and never get the
        // standing jump. Wading, feet down and head out, stays grounded.
        let wading = wet.wading(&config);
        // Treading (run 14): stood on the bed with the eyes under, the body
        // rises head out; deep water under it again, or the head out with
        // the feet down, ends it. A diver over deep water is never treading.
        state.treading = treads(
            state.treading,
            wet,
            wading,
            ground.grounded,
            || sea.depth_to_bed(&config, o.query_point(position)),
            &config,
        );
        if wet.eyes && (!wading || state.treading) {
            ground.grounded = false;
        }
        // MEASUREMENT (`bot-path-planner` design 7): a walker that will not
        // move, once a second while `PBD_WALK_TRACE` is set.
        if std::env::var_os("PBD_WALK_TRACE").is_some() && (time.elapsed_secs() % 1.0) < dt {
            bevy::log::info!(
                "WALK_TRACE axes {:?} jump {} grounded {} on {:?} wet body {} eyes {} vel {:?} drift {:?} climb {}",
                state.axes,
                state.jump,
                ground.grounded,
                ground.on,
                wet.body,
                wet.eyes,
                velocity.0,
                ground.drift,
                state.climb.is_some()
            );
        }
        let mut speed = if state.sprinting {
            config.sprint_speed * stride
        } else {
            config.walk_speed
        } * limits.control.walk_mult;
        // A road under the feet (`townsfolk` design 10): gravel is walked
        // faster.
        if ground.grounded
            && let Some(roads) = roads.as_deref()
        {
            speed *= roads.speed_at(o.query_point(position), HOLD_M);
        }
        // A cart in hand (`land-transport` design 11): no faster than it rolls.
        if let Some(cap) = pace.as_deref().and_then(|p| p.cap_mps) {
            speed = speed.min(cap.max(0.0));
        }
        if wet.body {
            speed *= config.water_movement_mult * limits.stamina.swim_speed_mult;
            if !state.sprinting {
                speed *= stride;
            }
        }
        // A way kept off the ground (`GroundState::drift`), until the feet
        // are down; water takes it off as it takes a fall.
        if ground.grounded {
            ground.drift = Vec3::ZERO;
        } else if wet.body {
            ground.drift *= (-config.water_drag_per_s * dt).exp();
        }
        let drift = ground.drift - up * ground.drift.dot(up);
        let planar = (right * state.axes.x + state.heading * state.axes.y) * speed + drift;
        let mut vertical = velocity.0.dot(up);
        let swimming = (wet.eyes && !wading) || (wet.body && !ground.grounded);
        // Winded or passed out in deep water the body floats head out
        // (design 12, 14): it rises while the eyes are under.
        let floating = (limits.floats() && swimming && wet.eyes) || (state.treading && wet.eyes);
        if let Some(activity) = activity.as_deref_mut() {
            let moving = state.axes.length() > 0.1;
            activity.head_in_water = wet.eyes;
            activity.in_deep_water = swimming && !wading;
            activity.effort = if swimming && !wading {
                match (moving, state.sprinting) {
                    (true, true) => pbd_core::survival::stamina::Effort::SwimSprint,
                    (true, false) => pbd_core::survival::stamina::Effort::Swim,
                    (false, _) => pbd_core::survival::stamina::Effort::Tread,
                }
            } else if ground.grounded && state.sprinting && moving {
                pbd_core::survival::stamina::Effort::Sprint
            } else {
                pbd_core::survival::stamina::Effort::None
            };
        }
        if state.jump || ((state.jump_held || floating) && swimming) {
            if swimming {
                // Continuous while held, as the reference does it. The second
                // arm is this project's own: with no jetpack behind it, a
                // swimmer floating at the surface beside a bank would have no
                // way out, so the thrust keeps working while the body is in
                // water and the feet are off the bottom.
                vertical =
                    (vertical + config.water_swim_force * dt).min(config.water_swim_max_rise);
            } else if ground.grounded {
                if let Some(activity) = activity.as_deref_mut() {
                    activity.jumps += 1;
                }
                vertical = config.jump_speed
                    * limits.jump_speed_mult()
                    * if wet.body && !wading {
                        config.water_submerged_jump_mult
                    } else {
                        1.0
                    };
                ground.grounded = false;
                state.wade_jump = wading;
            }
        }
        // A jump out of wading water rises at full strength: the drag is
        // for a swimmer and a fall into water, not a jump out of a shallow.
        // Only a JUMP (`swimming` 6): a swimmer holding the control in water
        // two layers deep is rising too, and taking that for a jump put land
        // gravity against the swim thrust, which lost, so a river's bed held
        // the swimmer with its eyes under. The jump's rise ends when the
        // walker stops rising or leaves the wading water.
        state.wade_jump &= wading && vertical > 0.0;
        let wading_jump = state.wade_jump;
        // Nor does it lighten gravity under one: the jump goes as high as
        // it does on land.
        submerged = wet.body && !wading_jump;
        if wet.body && !wading_jump {
            // Water takes the fall off, so a swimmer neither plummets nor
            // rockets. Horizontal is written outright from the input every
            // frame here, as it is in the reference, so a tangential drag
            // rate would have nothing to act on.
            vertical *= (-config.water_drag_per_s * dt).exp();
        }
        state.jump = false;
        velocity.0 = planar + up * vertical;
        rotation.0 = Quat::from_rotation_arc(Vec3::Y, up);
    }
    let gravity_scale = if submerged {
        config.water_gravity_mult
    } else {
        1.0
    };
    for mut forces in &mut walkers.p1() {
        let position = frame.0.origin + forces.position().0.as_dvec3();
        forces.apply_linear_acceleration(
            scene.gravity_at(position).acceleration().as_vec3() * gravity_scale,
        );
    }
}

/// Whether the walker treads water this frame (survival run 14). Wading
/// water is up to two layers over the feet, the eyes are at 1.6 m: between
/// the two a walker on the bed stood with its eyes under and drowned. It
/// starts on the bed (`grounded`, wading, the eyes under) and holds while
/// the body is in wading water over a bed no deeper than wading depth; it
/// ends with the feet down and the head out, or out of the water.
/// `depth_to_bed` is asked only while treading.
pub(crate) fn treads(
    was: bool,
    wet: WaterState,
    wading: bool,
    grounded: bool,
    depth_to_bed: impl FnOnce() -> f32,
    config: &WalkingConfig,
) -> bool {
    if !wet.body || (grounded && !wet.eyes) {
        return false;
    }
    if !was {
        return grounded && wading && wet.eyes;
    }
    depth_to_bed() <= config.water_wade_depth
}

/// Where the walker is against the water, as the reference asks it: three
/// probes up one column. The body probe gates speed, gravity and drag; the eye
/// probe gates the swim thrust and whether the walker can be grounded at all.
/// The surface is the radius the water pass DRAWS the sheet at, so the physics
/// and the picture cannot disagree about where the sea is.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct WaterState {
    pub body: bool,
    pub eyes: bool,
    /// How deep the water is over the feet, in metres; 0 where dry.
    pub depth: f32,
}

impl WaterState {
    /// In water no deeper than [`WalkingConfig::water_wade_depth`] (two
    /// layers), the head out or not.
    pub fn wading(&self, config: &WalkingConfig) -> bool {
        self.body && self.depth <= config.water_wade_depth
    }
}

/// The terrain and the sheet it is under, together, because answering where
/// the walker is against the water needs both and every caller needs the same
/// answer. The sheet radius is the one the water pass draws at.
#[derive(SystemParam)]
pub(crate) struct Sea<'w> {
    terrain: Res<'w, PlanetContact>,
    settings: Res<'w, crate::config::WaterSettings>,
}

impl Sea<'_> {
    /// The sheet the water pass draws: the sea's level less the sheet's
    /// offset. One level everywhere: the sea has no tide (`no-tides`).
    fn sheet_radius(&self) -> f32 {
        planet_radius() - self.settings.depth_offset_m
    }

    /// `point` is a planet point (`SimOrigin::query_point`).
    pub(crate) fn state(&self, config: &WalkingConfig, point: Vec3) -> WaterState {
        let direction = point.normalize_or(Vec3::Y);
        let feet = point.length() - HALF_HEIGHT;
        let sheet = self.sheet_radius();
        let sea_level = planet_radius() + crate::planet::terrain_config().sea_level_m;
        // The column first (`water-flow` E1, task 2 of the second pass): the
        // water the body is in, a pool or a flowing cell at its own level,
        // and the sea's own water at the drawn sheet. Probed from the
        // feet up to the eye, so a swimmer whose feet are over the bed still
        // finds the water they are in.
        let probe = |height: f32| {
            self.terrain
                .column_water(direction * (feet + height))
                .map(|top| top.map(|top| planet_radius() + top))
        };
        let in_column = [0.1, config.water_body_check_height, EYE_HEIGHT]
            .into_iter()
            .map(probe)
            .collect::<Vec<_>>();
        let on_tier = in_column.iter().all(Option::is_some);
        let in_water = in_column
            .iter()
            .flatten()
            .flatten()
            .copied()
            .reduce(f32::max);
        // On the tier the ground is the column's, which the feet stand on or
        // over; the height field's knows nothing of a pit or a cavern.
        let ground = if on_tier {
            feet
        } else {
            planet_radius() + crate::planet::surface_height(direction)
        };
        // Whether the sea's surface reaches this cell: the mark the sheet is
        // listed by and the eye reads (`ocean-environments` B22).
        let reached = self.terrain.sea_reached(direction);
        let surface = swim_surface(on_tier, in_water, sheet, sea_level, ground, reached);
        let Some(surface) = surface else {
            return WaterState::default();
        };
        WaterState {
            body: feet + config.water_body_check_height < surface,
            eyes: feet + EYE_HEIGHT < surface,
            depth: (surface - feet).max(0.0),
        }
    }

    /// How deep the water is at `point` from its surface down to the bed,
    /// metres; 0 out of the water. What a fall into water is judged by
    /// (`survival-mode` design 3, run 9): [`WaterState::depth`] is the water
    /// over the feet, a few centimetres on the frame a falling body first
    /// gets wet, so every water landing read as no depth and hurt as ground.
    pub(crate) fn depth_to_bed(&self, config: &WalkingConfig, point: Vec3) -> f32 {
        let state = self.state(config, point);
        if !state.body {
            return 0.0;
        }
        let direction = point.normalize_or(Vec3::Y);
        let feet = point.length() - HALF_HEIGHT;
        let floor = planet_radius() + crate::planet::surface_height(direction);
        let sea_level = planet_radius() + crate::planet::terrain_config().sea_level_m;
        let surface = water_cells_top(feet + state.depth, self.sheet_radius(), sea_level);
        water_to_bed(surface, feet, floor, |r| {
            self.terrain
                .column_material(direction * r)
                .map(|m| !(m.is_water() || m == pbd_core::terrain::Material::Air))
        })
    }
}

/// The top of the water's cells over a swimmer at `surface`: the sea's
/// level where the surface is the drawn sheet, which the water pass draws
/// `depth_offset_m` under it (run 10: water two layers deep read 1.6 m
/// from the sheet, one layer), and the surface itself for a pool or a
/// river at its own level.
fn water_cells_top(surface: f32, sheet: f32, sea_level: f32) -> f32 {
    if (surface - sheet).abs() < 0.01 {
        sea_level.max(surface)
    } else {
        surface
    }
}

/// The water's depth from `surface` down to the bed under `feet`: the
/// first solid layer met stepping down from the feet a layer at a time
/// (`solid_at(radius)`, `None` off the column tier, where the height
/// field's `floor` is the bed). At most 64 layers. The bed is the top of
/// that solid layer, on the layer's boundary, not the feet less a whole
/// number of steps (run 10: that was up to half a layer off either way, and
/// water two layers deep read 1.55-1.83 m, one layer). A layer is the
/// elevation step (1 m), not the walker's step height (1.05 m), which the
/// count used to divide by.
fn water_to_bed(
    surface: f32,
    feet: f32,
    floor: f32,
    solid_at: impl Fn(f32) -> Option<bool>,
) -> f32 {
    let step = crate::planet::terrain::ELEVATION_STEP;
    let mut bed = feet;
    for _ in 0..64 {
        match solid_at(bed - 0.5 * step) {
            None => return (surface - floor).max(0.0),
            Some(true) => {
                let solid = bed - 0.5 * step;
                let top =
                    planet_radius() + ((solid - planet_radius()) / step).floor() * step + step;
                return (surface - top).max(0.0);
            }
            Some(false) => bed -= step,
        }
    }
    (surface - bed).max(0.0)
}

/// Where the walker is against the water now, the same answer its own
/// motion reads: for a repro record (`repro-capture`). `None` with no walker
/// or no terrain yet.
pub fn walker_water(world: &mut World) -> Option<WaterState> {
    let config = *world.get_resource::<WalkingConfig>()?;
    world.get_resource::<PlanetContact>()?;
    let position = world
        .query_filtered::<&Position, With<Walker>>()
        .iter(world)
        .next()?
        .0;
    let at = crate::sim_origin::origin_of(world).query_point(position);
    let mut sea = bevy::ecs::system::SystemState::<Sea>::new(world);
    Some(sea.get(world).state(&config, at))
}

/// The walker's feet, body-local: where it stands, for a repro record.
pub fn walker_feet(world: &mut World) -> Option<Vec3> {
    let position = world
        .query_filtered::<&Position, With<Walker>>()
        .iter(world)
        .next()?
        .0;
    let o = crate::sim_origin::origin_of(world);
    Some(o.query_point(position) - o.up_at(position) * HALF_HEIGHT)
}

/// The surface a body swims under, as a radius, or `None` where it is dry
/// (`water-flow` E10). `on_tier`: the column answers here; `in_water`: the
/// top of the water the column puts the body in (a pool, a flowing cell at
/// its own level, the sea's water); `sheet`: the drawn sea's radius;
/// `ground`: the ground under the body (on the tier the feet, off it the
/// height field's); `reached`: the sea's surface reaches this cell
/// (`ocean-environments` B22). The sea's water in the column is swum to the
/// sheet; a dry column the sea reaches to the sheet where it stands over its
/// ground (a pit or a cavern the sea's surface reaches); off the tier, the
/// height field's sea.
pub(crate) fn swim_surface(
    on_tier: bool,
    in_water: Option<f32>,
    sheet: f32,
    sea_level: f32,
    ground: f32,
    reached: bool,
) -> Option<f32> {
    if on_tier {
        match in_water {
            // Water topping out at sea level is the sea's: the sheet.
            Some(top) if (top - sea_level).abs() < 0.01 => Some(sheet),
            Some(top) => Some(top),
            None => (reached && ground < sheet).then_some(sheet),
        }
    } else {
        (ground < sheet).then_some(sheet)
    }
}

/// The walker's world, as the bot's route model asks it (`bot-pathfinding`
/// 9.8): the same terrain and the same pieces the walker collides with (the
/// towns', the player's builds with the sites' scaffolding and hangars, the
/// roads, the townspeople, the ships' decks), asked by the walker's own
/// footprint and sweep. One answer for both: the route model never keeps a
/// second list of solids that can fall out of step with this one.
#[derive(SystemParam)]
pub struct WalkWorld<'w> {
    terrain: Option<Res<'w, PlanetContact>>,
    config: Option<Res<'w, WalkingConfig>>,
    towns: Option<Res<'w, Structures>>,
    builds: Option<Res<'w, PlayerStructures>>,
    roads: Option<Res<'w, crate::roads::RoadPieces>>,
    people: Option<Res<'w, crate::townsfolk::TownsfolkSolids>>,
    ships: Option<Res<'w, crate::ships::ShipDecks>>,
}

impl WalkWorld<'_> {
    /// The query, once the terrain is in.
    pub fn query(&self) -> Option<WalkQuery<'_>> {
        Some(WalkQuery {
            terrain: self.terrain.as_deref()?,
            config: self.config.as_deref().copied().unwrap_or_default(),
            meets: Meets {
                towns: self.towns.as_deref(),
                builds: self.builds.as_deref(),
                roads: self.roads.as_deref(),
                people: self.people.as_deref(),
                ships: self.ships.as_deref(),
                origin: crate::sim_origin::SimFrame::default().0,
                near: None,
            },
        })
    }
}

/// [`WalkWorld`] read for one frame. Blocks are (cell, layer), a layer a
/// metre from `column::BASE_M`.
pub struct WalkQuery<'a> {
    terrain: &'a PlanetContact,
    config: WalkingConfig,
    meets: Meets<'a>,
}

impl<'a> WalkQuery<'a> {
    #[cfg(test)]
    pub(crate) fn of(terrain: &'a PlanetContact, meets: Meets<'a>) -> Self {
        Self {
            terrain,
            config: WalkingConfig::default(),
            meets,
        }
    }

    /// The planet point of a block's centre column at `lift` m over its
    /// line.
    fn point(cell: u32, layer: u16, lift: f64) -> Option<DVec3> {
        let dir = pbd_core::cell_key::key_direction(cell)?.as_dvec3();
        let alt = f64::from(pbd_core::column::layer_altitude(usize::from(layer)));
        Some(dir * (f64::from(crate::planet::planet_radius()) + alt + lift))
    }

    /// The block's material in the walker's own contact column (the tier
    /// the walker stands on, which may differ from the save's newest edits
    /// until it catches up): `None` off the tier.
    pub fn block_material(&self, cell: u32, layer: u16) -> Option<pbd_core::terrain::Material> {
        self.terrain
            .column_material(Self::point(cell, layer, 0.5)?.as_vec3())
    }

    /// Whether the block's middle lies under the floor the walker stands
    /// on there (the column's drawn run top, which a cap can raise over the
    /// block's own material, or off the tier the height field's): what the
    /// walker treats as solid, wherever it is (bot-pathfinding 9.9).
    pub fn block_solid(&self, cell: u32, layer: u16) -> Option<bool> {
        // Asked where the walker's feet would be, a skin over the line, as
        // the walker asks: a floor found more than half the block over the
        // line is what the walker would be put up onto, so the block is
        // solid to it.
        let feet = Self::point(cell, layer, f64::from(CONTACT_SKIN))?;
        let line = feet.length() - f64::from(CONTACT_SKIN);
        let stand = self.terrain.stand(feet.as_vec3());
        Some(f64::from(stand.floor_radius) > line + 0.5)
    }

    /// The first surface under a planet point, as the walker meets it
    /// (`drop-and-trash` design 7): the column tier's floor and the highest
    /// top of a piece (a town's, a build's, a road, a ship's deck) at most
    /// `reach` m over the point, as a radius in f64, and whether the point is
    /// in water. `None` off the column tier, where the ground is the coarse
    /// level's and metres off.
    pub fn floor_under(&self, point: DVec3, reach: f32) -> Option<(f64, bool)> {
        let at = point.as_vec3();
        self.terrain.finest_cell(at.normalize_or(Vec3::Y))?;
        let stand = self.terrain.stand(at + at.normalize_or(Vec3::Y) * reach);
        let ground = stand.floor_precise;
        let wet = stand.water_depth > 0.0 && point.length() < ground + f64::from(stand.water_depth);
        let (piece, _) = self.meets.stand(point, reach);
        Some((piece.map_or(ground, |(f, _)| f.max(ground)), wet))
    }

    /// Whether a piece fills the block, as the walker meets it: its centre
    /// inside a piece's solid, or a piece's floor standing in the block's
    /// upper part (a slab whose top a body would stand on from the block
    /// over it).
    pub fn piece_solid(&self, cell: u32, layer: u16) -> bool {
        let Some(mid) = Self::point(cell, layer, 0.5) else {
            return false;
        };
        if self.meets.holds(mid) {
            return true;
        }
        let Some(top) = Self::point(cell, layer, 0.999) else {
            return false;
        };
        let line = top.length() - 0.999;
        let (floor, _) = self.meets.stand(top, 0.0);
        floor.is_some_and(|(f, _)| f > line + 0.5 && f <= line + 1.0 + 0.05)
    }

    /// Whether the walker carries a body standing in `from` into `to`: a
    /// ghost body run tick by tick through the walker's own step
    /// ([`step_body`]: the sweep, its slides and turned tries), walking at
    /// the walk speed toward `to`'s middle; falling where it is not on
    /// anything, floating in water, and starting a step up at the higher
    /// layer (the jump). `Err` with what stopped it.
    pub fn passes(&self, from: (u32, u16), to: (u32, u16)) -> Result<(), String> {
        let skin = f64::from(HALF_HEIGHT + CONTACT_SKIN);
        let start_layer = from.1.max(to.1);
        let lift = if to.1 > from.1 { skin + 0.1 } else { skin };
        let (Some(a), Some(b)) = (
            Self::point(from.0, start_layer, lift),
            Self::point(to.0, to.1, skin),
        ) else {
            return Err("a cell with no direction".into());
        };
        // On a ladder (`vehicle-yards` design 10, "The staging's ladder"):
        // a layer up or down it where the walker's own grip holds a body at
        // both, and off its top onto the landing.
        let feet_at = |b: (u32, u16)| Self::point(b.0, b.1, 0.05);
        if let Some(held) = feet_at(from).and_then(|f| self.meets.grip(f)) {
            if from.0 == to.0 {
                return match feet_at(to).and_then(|f| self.meets.grip(f)) {
                    Some(_) => Ok(()),
                    None => Err("off the ladder".into()),
                };
            }
            let landing_to = Self::point(to.0, to.1, 0.0)
                .map(|p| p.normalize().distance(held.landing.normalize()) * p.length());
            if to.1 >= from.1 && landing_to.is_some_and(|d| d < 2.0) {
                return Ok(());
            }
        } else if from.0 == to.0 {
            return Err("no ladder".into());
        } else if to.1 <= from.1 + 1 && feet_at(to).and_then(|f| self.meets.grip(f)).is_some() {
            // Taking hold of a ladder from beside its foot.
            return Ok(());
        }
        let o = SimOrigin {
            frame: crate::sim_origin::HOME,
            origin: a,
        };
        let meets = Meets {
            origin: o,
            ..self.meets
        };
        let dt = 1.0 / 60.0;
        let speed = self.config.walk_speed;
        let target = (b - a).as_vec3();
        let mut pos = Vec3::ZERO;
        let mut grounded = to.1 <= from.1;
        let mut vertical = 0.0_f32;
        let mut still = 0;
        let ticks = ((target.length() / (speed * dt)) as usize) * 4 + 120;
        for _ in 0..ticks {
            let up = o.up_at(pos);
            let to_go = target - pos;
            let along = to_go - up * to_go.dot(up);
            if along.length() < 0.5 && to_go.dot(up).abs() < 1.0 {
                return Ok(());
            }
            let wet = self
                .terrain
                .stand(
                    (o.origin + pos.as_dvec3() - up.as_dvec3() * f64::from(HALF_HEIGHT)).as_vec3(),
                )
                .water_depth
                > 0.0;
            if grounded || wet {
                vertical = 0.0;
            } else {
                vertical -= 9.8 * dt;
            }
            let step = along.normalize_or_zero() * (speed * dt).min(along.length());
            let mut velocity = step / dt + up * vertical;
            let dest = pos + step + up * vertical * dt;
            let (next, on, _) = step_body(
                &o,
                pos,
                dest,
                grounded,
                &mut velocity,
                &self.config,
                self.terrain,
                meets,
            );
            if (next - pos).length() < 0.002 {
                still += 1;
                if still > 30 {
                    break;
                }
            } else {
                still = 0;
            }
            pos = next;
            grounded = on;
        }
        let at = o.origin + pos.as_dvec3();
        let ahead = at + (b - at).normalize() * 0.3;
        let fp = footprint_in(self.terrain, meets, ahead, self.config.step_height);
        let feet = at.length() - f64::from(HALF_HEIGHT);
        let short = (target - pos).length();
        Err(format!(
            "stopped {short:.1} m short: support {:+.2} m, ceiling {:?}, inside a piece {}, on {:?}",
            f64::from(fp.support) - feet,
            fp.ceiling.map(|c| f64::from(c) - feet),
            meets.holds(ahead),
            fp.on
        ))
    }
}

/// What the body at `position` stands between: the highest floor and the
/// lowest ceiling over its five-point footprint.
struct Footprint {
    support: f32,
    /// `support` in f64, what the body is stood on (`world-frames`): the
    /// f32 holds half a millimetre at the planet's radius.
    support_precise: f64,
    ceiling: Option<f32>,
    water: bool,
    /// The piece whose floor is the support, where one is.
    on: Option<Piece>,
}

fn footprint(terrain: &PlanetContact, point: DVec3) -> Footprint {
    footprint_in(terrain, Meets::default(), point, 0.0)
}

/// The footprint with the towns' floors and stairs in it: at each point the
/// higher of the terrain's floor and the highest town floor within `reach`
/// of the feet, and the lower of their ceilings.
fn footprint_in(terrain: &PlanetContact, meets: Meets, point: DVec3, reach: f32) -> Footprint {
    // A planet point in f64 (`world-frames` 10.3): the feet are laid in f64
    // and the pieces answer in f64; the terrain is asked at their f32 cast.
    let up = point.normalize();
    let tangent = up.any_orthonormal_vector() * f64::from(BODY_RADIUS);
    let cross = up.cross(tangent);
    // The query is made at the FEET: a column answers the run at or below the
    // point asked, and the body's centre can be a metre up a wall the feet
    // are standing beside.
    let feet_radius = point.length() - f64::from(HALF_HEIGHT);
    let mut support = 0.0_f32;
    let mut support_precise = 0.0_f64;
    let mut ceiling: Option<f32> = None;
    let mut water = false;
    let mut on = None;
    for offset in [DVec3::ZERO, tangent, -tangent, cross, -cross] {
        let feet = (point + offset).normalize() * feet_radius;
        let mut stand = terrain.stand(feet.as_vec3());
        let mut piece = None;
        let (floor, roof) = meets.stand(feet, reach);
        if let Some((f, n)) = floor
            && f as f32 >= stand.floor_radius
        {
            stand.floor_radius = f as f32;
            stand.floor_precise = f;
            piece = Some(n);
        }
        stand.ceiling_radius = match (stand.ceiling_radius, roof) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        // The SOLID ground, which under a water cap is the seabed. Taking
        // the sheet put the walker on top of the sea as if it were a floor,
        // which is the other half of why water read as a wall.
        if stand.floor_radius > support || (on.is_none() && stand.floor_radius >= support) {
            on = piece;
        }
        support = support.max(stand.floor_radius);
        support_precise = support_precise.max(stand.floor_precise);
        // The max floor keeps an edge stable; the MIN ceiling is the same
        // rule read upward, so a head against any part of a roof is a head
        // against the roof.
        ceiling = match (ceiling, stand.ceiling_radius) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        water |= stand.water_depth > 0.0;
    }
    Footprint {
        support,
        support_precise,
        ceiling,
        water,
        on,
    }
}

/// How far into a wall a footprint point may sit and still be the rounding's
/// (`wall-snap`): a position on the planet holds about 0.5 mm in an `f32`.
const SLIVER_M: f32 = 0.01;

/// The support a body at `position` stands on when a point of its footprint
/// only grazes a wall: the least of the footprint's supports nudged
/// [`SLIVER_M`] eight ways round it. A point a millimetre inside a wall is
/// clear of it in at least one nudge; a body truly in a wall is in it in all
/// of them.
fn support_past_sliver(terrain: &PlanetContact, meets: Meets, point: DVec3, reach: f32) -> f32 {
    let up = point.normalize();
    let e1 = up.any_orthonormal_vector() * f64::from(SLIVER_M);
    let e2 = up.cross(e1);
    [e1, -e1, e2, -e2, e1 + e2, e1 - e2, -e1 + e2, -e1 - e2]
        .into_iter()
        .map(|nudge| {
            let at = (point + nudge).normalize() * point.length();
            footprint_in(terrain, meets, at, reach).support
        })
        .fold(f32::INFINITY, f32::min)
}

/// Whether a body standing on `support` has room under `ceiling`.
fn headroom(support: f32, ceiling: Option<f32>) -> bool {
    ceiling.is_none_or(|c| c - (support + CONTACT_SKIN) >= 2.0 * HALF_HEIGHT + CONTACT_SKIN)
}

/// The floor and ceiling at the body's centre alone, with the pieces in
/// them: what [`free_standing`] asks, so a footprint point grazing a wall or
/// under an overhang's edge never reads as the body being trapped.
fn centre_stand(
    terrain: &PlanetContact,
    meets: Meets,
    at: DVec3,
    reach: f32,
) -> (f64, Option<f32>) {
    let feet = at.normalize() * (at.length() - f64::from(HALF_HEIGHT));
    let stand = terrain.stand(feet.as_vec3());
    let (floor, roof) = meets.stand(feet, reach);
    let floor = match floor {
        Some((f, _)) if f >= stand.floor_precise => f,
        _ => stand.floor_precise,
    };
    let ceiling = match (stand.ceiling_radius, roof) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    (floor, ceiling)
}

/// How far up [`free_standing`] looks for room, m.
const FREE_SEARCH_M: f64 = 64.0;

/// How far sideways [`free_standing`] looks for room, m, and its step.
const PUSH_SIDE_M: f64 = 4.0;
const PUSH_SIDE_STEP_M: f64 = 0.5;

/// The pushes [`free_standing`] tries, as (sideways, up) in metres along
/// the tangent directions and the up axis, shortest first: straight up,
/// and eight headings round the body at each sideways step and each rise.
fn push_offsets() -> Vec<(f64, f64, f64)> {
    let mut out = Vec::new();
    let mut up = 0.0;
    while up <= FREE_SEARCH_M {
        let mut side = 0.0;
        while side <= PUSH_SIDE_M {
            let headings = if side == 0.0 { 1 } else { 8 };
            for k in 0..headings {
                let a = f64::from(k) / f64::from(headings) * std::f64::consts::TAU;
                let (east, north) = (a.cos() * side, a.sin() * side);
                if side > 0.0 || up > 0.0 {
                    out.push((east, north, up));
                }
            }
            side += PUSH_SIDE_STEP_M;
        }
        up += 0.25;
    }
    out.sort_by(|a, b| {
        let da = a.0 * a.0 + a.1 * a.1 + a.2 * a.2;
        let db = b.0 * b.0 + b.1 * b.1 + b.2 * b.2;
        da.total_cmp(&db)
    });
    out
}

/// Where a trapped body is pushed to, as its new centre, or `None` where it
/// is not trapped. Trapped is no room for a body where it stands (a pocket
/// one cell high under an overhang, which refuses every step as a passage
/// too low and leaves nothing to slide along, or a site piece built round
/// it), or the feet sunk more than a step into the ground (a pose saved or
/// put inside solid). Either way no input moves it, and a player is never
/// frozen (`swimming`, found 2026-12-04). It goes to the nearest open
/// standing spot, sideways or up, whichever push is shortest (owner,
/// 2026-12-04: "it should just build and push player").
fn free_standing(terrain: &PlanetContact, meets: Meets, at: DVec3, reach: f32) -> Option<DVec3> {
    let radius = at.length();
    let feet = radius - f64::from(HALF_HEIGHT);
    let (floor, ceiling) = centre_stand(terrain, meets, at, reach);
    let sunk = floor - feet > f64::from(reach.max(0.1));
    let room = headroom(floor as f32, ceiling);
    // The whole footprint too: the sweep refuses any step into a place with
    // no room over the footprint, so a body only gets into one by being put
    // there (a load, a piece built round it; the yard's slab at `yard-cp`),
    // and from there every step is refused.
    let fp = footprint_in(terrain, meets, at, reach);
    let fp_room = headroom(fp.support, fp.ceiling);
    if !sunk && room && fp_room {
        return None;
    }
    let up = at / radius;
    let east = up.any_orthonormal_vector();
    let north = up.cross(east);
    for (e, n, rise) in push_offsets() {
        let probe = feet + rise;
        let dir = (up * radius + east * e + north * n).normalize();
        let point = dir * (probe + f64::from(HALF_HEIGHT));
        let (floor, ceiling) = centre_stand(terrain, meets, point, reach);
        let fp = footprint_in(terrain, meets, point, reach);
        let floor = floor.max(fp.support_precise);
        // A spot to stand on: ground within a step under the probed feet,
        // not a drop, and room for the body over it.
        if floor <= probe + 0.01
            && floor >= probe - f64::from(reach.max(0.1))
            && floor > 0.0
            && headroom(floor as f32, ceiling)
            && headroom(fp.support, fp.ceiling)
        {
            return Some(dir * (floor + f64::from(HALF_HEIGHT + CONTACT_SKIN)));
        }
    }
    None
}

/// One sweep of the body from `start` toward `destination`.
struct Swept {
    accepted: Vec3,
    grounded: bool,
    /// Whether the move was refused anywhere along it, with a face to slide
    /// along or not.
    refused: bool,
    /// Where the sweep was refused: the face's normal along the ground,
    /// pointing back at the body, and the tangential velocity before the
    /// refusal took it.
    blocked: Option<(Vec3, Vec3)>,
}

/// The support's fall across a body at `at`, along the ground: the normal
/// of a rise too tall to step, from the terrain's columns and the towns'
/// floors round it. None on level ground, where there is no face to slide
/// along (a passage too low).
fn rise_normal(terrain: &PlanetContact, meets: Meets, at: DVec3, reach: f32) -> Option<Vec3> {
    let up = at.normalize();
    let e1 = up.any_orthonormal_vector();
    let e2 = up.cross(e1);
    let probe = |d: DVec3| {
        footprint_in(
            terrain,
            meets,
            (at + d * 0.25).normalize() * at.length(),
            reach,
        )
        .support
    };
    let g = e1.as_vec3() * (probe(e1) - probe(-e1)) + e2.as_vec3() * (probe(e2) - probe(-e2));
    (g.length() > 1e-3).then(|| -g.normalize())
}

/// Sweep the body in 0.2 m pieces. Steep rises block horizontal travel
/// unless the jump has already lifted the feet above the ledge; a walker
/// that was grounded is held to a floor up to [`HOLD_M`] below
/// (`tenebris-towns` section 4), so it comes down a stair on it.
#[allow(clippy::too_many_arguments)]
fn sweep(
    o: &SimOrigin,
    start: Vec3,
    destination: Vec3,
    was_grounded: bool,
    velocity: &mut Vec3,
    config: &WalkingConfig,
    terrain: &PlanetContact,
    meets: Meets,
) -> Swept {
    let reach = config.step_height;
    let segments = (start.distance(destination) / 0.2).ceil().clamp(1.0, 128.0) as u32;
    let mut accepted = start;
    let mut grounded = false;
    let hold = if was_grounded { HOLD_M } else { 0.03 };
    for i in 1..=segments {
        // Local positions (`world-frames`); the queries are planet points,
        // which hold half a millimetre and are only asked, never stored.
        let candidate = start.lerp(destination, i as f32 / segments as f32);
        let query = world_point(o, candidate);
        let Footprint {
            support,
            support_precise,
            ceiling,
            ..
        } = footprint_in(terrain, meets, query, reach);
        let feet = (o.radius_at(candidate) - HALF_HEIGHT as f64) as f32;
        let old_feet = (o.radius_at(accepted) - HALF_HEIGHT as f64) as f32;
        let rise = support + CONTACT_SKIN - feet;
        let can_step = was_grounded && support + CONTACT_SKIN - old_feet <= config.climb_m();
        // A passage lower than the body is a wall, exactly as a tall rise
        // is: Tenebris's headroom check in `try_horizontal_step`, and what
        // stops a walker forcing their head into a low tunnel.
        let low = i > 0 && !headroom(support, ceiling);
        // A town's wall is a wall as a rise is (slice 2a). A body already
        // in a solid (a town built round it) is let walk out of it.
        let walled = meets.holds(query) && !meets.holds(world_point(o, accepted));
        // Water used to be a wall here, which is why the sea could be
        // looked at and never entered. It is passable now: the seabed is
        // ordinary ground, and what stops a swimmer is the seabed's own
        // rise, exactly as on land.
        if low || walled || (rise > 0.03 && !can_step && support + CONTACT_SKIN - old_feet > 0.03) {
            let normal = if walled {
                meets.push_normal(query)
            } else if low {
                None
            } else {
                rise_normal(terrain, meets, query, reach)
            };
            // Keep the last accepted angular position, allowing vertical
            // jump/fall along it to continue against a blocked wall.
            let old_up = o.up_at(accepted);
            let tangential = *velocity - old_up * velocity.dot(old_up);
            // Only block tangential motion. Preserve the full fixed tick's
            // vertical displacement, independent of the first hit fraction.
            // The floor under the body where it stays. A body pressed against
            // a wall rests with a footprint point within a millimetre of the
            // wall's edge, and re-rounding its direction in the radial move
            // below (a swimmer sinking, a walker held at a floor) puts that
            // point inside the wall every so often: read as the support, it
            // stood the body on the wall's top in one tick, at any height
            // (`wall-snap`). So the body is raised over where it stands only
            // to what it stands on past such a sliver: a body truly in a wall
            // (a pillar built beside it) is put on it as before.
            let at = world_point(o, accepted);
            let support = footprint_in(terrain, meets, at, reach).support;
            let raise_to = if support > old_feet - CONTACT_SKIN {
                support_past_sliver(terrain, meets, at, reach).max(old_feet - CONTACT_SKIN)
            } else {
                support
            };
            let floor = support.min(raise_to) as f64 + (HALF_HEIGHT + CONTACT_SKIN) as f64;
            accepted = o.with_radius(accepted, o.radius_at(destination).max(floor));
            *velocity = old_up * velocity.dot(old_up);
            // Not rising, to within the rounding a slide leaves in the
            // vertical (the same 1e-4 as the hold below): an exact zero test
            // let a walker standing still against a wall lose its footing.
            grounded = o.radius_at(accepted) <= floor + 0.03 && velocity.dot(old_up) <= 1e-4;
            if grounded {
                *velocity = Vec3::ZERO;
            }
            return Swept {
                accepted,
                grounded,
                refused: true,
                blocked: normal.map(|n| (n, tangential)),
            };
        }
        // Not rising: a slide's velocity is along the ground to within the
        // rounding of taking one vector from another.
        let up = o.up_at(candidate);
        let stood = support_precise + f64::from(HALF_HEIGHT + CONTACT_SKIN);
        if rise >= -hold && velocity.dot(up) <= 1e-4 {
            accepted = o.with_radius(candidate, stood);
            let inward_speed = velocity.dot(up).min(0.0);
            *velocity -= up * inward_speed;
            grounded = true;
        } else if can_step && rise > 0.0 {
            accepted = o.with_radius(candidate, stood);
            grounded = true;
        } else {
            accepted = candidate;
            grounded = false;
        }
    }
    Swept {
        accepted,
        grounded,
        refused: false,
        blocked: None,
    }
}

/// One step of the walker's body from `start` toward `destination`: the
/// sweep, its slides along a face (twice at most, for a corner), and the
/// move turned away from the wish where the slides made under half of it
/// (`wall-snap`). The walker's own step, run by `resolve_ground` for the
/// body and by [`WalkQuery::passes`] for a ghost (`bot-pathfinding` 9.9).
/// Returns where the body is, whether it is grounded, and the face the move
/// was first refused at.
#[allow(clippy::too_many_arguments)]
fn step_body(
    o: &SimOrigin,
    start: Vec3,
    destination: Vec3,
    was_grounded: bool,
    velocity: &mut Vec3,
    config: &WalkingConfig,
    terrain: &PlanetContact,
    meets: Meets,
) -> (Vec3, bool, Option<Vec3>) {
    let mut start = start;
    let mut destination = destination;
    let mut accepted = start;
    let mut grounded = false;
    // The face the move was first refused at, for the climb out of the
    // water (`swimming` 4).
    let mut face = None;
    // The velocity along the ground before the first refusal took it.
    let mut first_tangential = None;
    let (wish_from, wish_to) = (start, destination);
    for slide in 0..3 {
        let swept = sweep(
            o,
            start,
            destination,
            was_grounded,
            velocity,
            config,
            terrain,
            meets,
        );
        accepted = swept.accepted;
        grounded = swept.grounded;
        let Some((normal, tangential)) = swept.blocked else {
            break;
        };
        face = face.or(Some(normal));
        first_tangential = first_tangential.or(Some(tangential));
        let up = o.up_at(accepted);
        let rest = destination - accepted;
        let rest = rest - up * rest.dot(up);
        let into = rest.dot(normal);
        let along = rest - normal * into;
        if slide == 2 || into >= 0.0 || along.length() < 1e-3 {
            break;
        }
        // The velocity keeps its part along the face, too.
        let tangential = tangential - normal * tangential.dot(normal).min(0.0);
        *velocity = up * velocity.dot(up) + tangential - up * tangential.dot(up);
        start = accepted;
        destination = o.with_radius(accepted + along, o.radius_at(accepted));
    }
    // The slide along the face's normal stops dead at a corner of the
    // hex zig-zag: the normal is the support's fall over the probes round
    // the body, which at a corner is neither face's, so the move along it
    // is refused again (`wall-snap`). Where the slides made under half
    // the move, the move is tried turned away from the wish, 10 degrees
    // at a time up to 80 either way and shortened to its part along the
    // wish, and the first that is not refused is taken. A wall met head
    // on refuses all of them, as it refused the slide.
    if let Some(first) = first_tangential {
        let up = o.up_at(wish_from);
        let wish = wish_to - wish_from;
        let wish = wish - up * wish.dot(up);
        let length = wish.length();
        let made = (accepted - wish_from).dot(wish / length.max(1e-6));
        if length > 1e-3 && made < 0.5 * length {
            let here = o.up_at(accepted);
            let speed = (first - up * first.dot(up)).length();
            let remaining = length - made.max(0.0);
            'turn: for step in 1..=8 {
                let angle = (10.0 * step as f32).to_radians();
                for sign in [1.0, -1.0] {
                    let way =
                        tangent_heading(Quat::from_axis_angle(here, sign * angle) * wish, here);
                    let to = o.with_radius(
                        accepted + way * remaining * angle.cos(),
                        o.radius_at(accepted),
                    );
                    let mut turned = *velocity;
                    let swept = sweep(
                        o,
                        accepted,
                        to,
                        was_grounded,
                        &mut turned,
                        config,
                        terrain,
                        meets,
                    );
                    if !swept.refused && (swept.grounded || !was_grounded) {
                        let up = o.up_at(swept.accepted);
                        *velocity = up * turned.dot(up) + way * speed * angle.cos();
                        accepted = swept.accepted;
                        grounded = swept.grounded;
                        break 'turn;
                    }
                }
            }
        }
    }
    (accepted, grounded, face)
}

/// How far round the body a step's pieces are picked from, m: more than a
/// step, its slides, the turned tries and the probes round the body reach.
const NEAR_PIECES_M: f64 = 12.0;

/// `PBD_NEAR_OFF` set: the ground check asks every piece (a measurement).
fn near_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("PBD_NEAR_OFF").is_some())
}

/// Swept support with a small capsule footprint, the towns' floors and
/// stairs in it. A refused move slides: the part of it along the face is
/// swept again, twice at most, for a corner (`tenebris-towns` section 4).
#[allow(clippy::too_many_arguments)]
fn resolve_ground(
    mut state: ResMut<WalkingState>,
    config: Res<WalkingConfig>,
    terrain: Res<PlanetContact>,
    sea: Sea,
    structures: Option<Res<Structures>>,
    builds: Option<Res<PlayerStructures>>,
    roads: Option<Res<crate::roads::RoadPieces>>,
    people: Option<Res<crate::townsfolk::TownsfolkSolids>>,
    ships: Option<Res<crate::ships::ShipDecks>>,
    time: Res<Time>,
    mut walkers: Query<(&mut Position, &mut LinearVelocity, &mut GroundState), With<Walker>>,
    space: crate::SimSpace,
    mut lift: ResMut<Lift>,
    limits: Option<Res<crate::survival::WalkerLimits>>,
) {
    if !state.active {
        return;
    }
    // A winded swimmer cannot climb out (`survival-mode` design 12).
    let can_climb_out = limits.is_none_or(|l| l.stamina.can_climb_out);
    let o = space.origin();
    let o = &o;
    // A block set under the feet: up onto it, no speed from it.
    if lift.0 > 0.0 {
        for (mut position, mut velocity, mut ground) in &mut walkers {
            let up = o.up_at(position.0);
            position.0 += up * lift.0;
            ground.previous = position.0;
            let down = velocity.0.dot(up).min(0.0);
            velocity.0 -= up * down;
        }
        lift.0 = 0.0;
    }
    let every = Meets {
        towns: structures.as_deref(),
        builds: builds.as_deref(),
        roads: roads.as_deref(),
        people: people.as_deref(),
        ships: ships.as_deref(),
        origin: *o,
        near: None,
    };
    let motion = |piece: Option<Piece>| match piece {
        Some(Piece::Ship(e)) => ships.as_deref().and_then(|d| d.at(e)).map(|d| d.motion),
        _ => None,
    };
    for (mut position, mut velocity, mut ground) in &mut walkers {
        // The pieces a step can meet: within `NEAR_PIECES_M` of where the
        // body was and where it would go (a step is a few centimetres; the
        // slides and the turned tries stay within a body's length of it).
        let here = world_point(o, ground.previous);
        let near = every.near_to(
            here,
            NEAR_PIECES_M + f64::from(ground.previous.distance(position.0)),
        );
        // MEASUREMENT (`memory-leak`): `PBD_NEAR_OFF` asks every piece, for
        // an A/B of the near pieces in one exe.
        let meets = Meets {
            near: (!near_off()).then_some(&near[..]),
            ..every
        };
        if let Some(mut climb) = state.climb {
            climb.t = (climb.t + time.delta_secs() / config.water_climb_secs.max(1e-3)).min(1.0);
            position.0 = climb.at(o, climb.t);
            ground.previous = position.0;
            velocity.0 = Vec3::ZERO;
            ground.drift = Vec3::ZERO;
            ground.on = None;
            ground.on_deck = None;
            ground.grounded = climb.t >= 1.0;
            state.climb = (climb.t < 1.0).then_some(climb);
            continue;
        }
        // A ladder (`vehicle-yards` design 10, "The staging's ladder"):
        // pressing toward it climbs, away from it climbs down; Space lets go,
        // or near the top steps off onto the landing. From the water too.
        if ladder_step(
            o,
            &mut state,
            &terrain,
            meets,
            &config,
            can_climb_out,
            time.delta_secs(),
            &mut position.0,
            &mut ground,
        ) {
            velocity.0 = Vec3::ZERO;
            continue;
        }
        // A body with no room where it stands, or sunk in the ground, is
        // lifted out before it moves: nothing else would ever move it.
        if let Some(to) = free_standing(
            &terrain,
            meets,
            world_point(o, ground.previous),
            config.step_height,
        ) {
            let from = world_point(o, ground.previous);
            let pushed = o.to_local(pbd_core::world_frame::WorldPos::new(o.frame, to));
            let shift = pushed - ground.previous;
            info!(
                "PLAYER_PUSHED {:.2} m (from {from:?} to {to:?})",
                from.distance(to)
            );
            ground.previous = pushed;
            position.0 += shift;
            let up = o.up_at(pushed);
            let down = velocity.0.dot(up).min(0.0);
            velocity.0 -= up * down;
        }
        let was_grounded = ground.grounded;
        let (mut accepted, grounded, face) = step_body(
            o,
            ground.previous,
            position.0,
            was_grounded,
            &mut velocity.0,
            &config,
            &terrain,
            meets,
        );
        // The head against a ceiling. A jump under a cave roof stops at the
        // roof: the body drops to hang under it and the rise is taken off,
        // tangential motion kept. Underwater only the rise goes, so a swimmer
        // against rock stops rather than being snapped.
        let at = world_point(o, accepted);
        let wet = sea.state(&config, at.as_vec3());
        let roof = meets.ceiling(at);
        let ceiling = match (
            footprint_in(&terrain, meets, at, config.step_height).ceiling,
            roof,
        ) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if let Some(ceiling) = ceiling {
            let up = o.up_at(accepted);
            let head = o.radius_at(accepted) + HALF_HEIGHT as f64;
            if head > (ceiling - CONTACT_SKIN) as f64 {
                // Under water too, a head that has just come up into the
                // roof is held under it (owner, 2026-11-19: "looks like he
                // can swim up cielings"): taking the rise off alone let the
                // water's lift put it back each step, and the swimmer crept
                // up through rock. One already deep in rock is not snapped.
                let into = head - (ceiling - CONTACT_SKIN) as f64;
                if !wet.body || into < SWIM_ROOF_HOLD_M {
                    accepted = o.with_radius(
                        accepted,
                        ceiling as f64 - (HALF_HEIGHT + CONTACT_SKIN) as f64,
                    );
                }
                let rise = velocity.0.dot(up).max(0.0);
                velocity.0 -= up * rise;
            }
        }
        // Pressing into a low bank from the water climbs it (`swimming` 4).
        if let Some(face) = face
            && config.auto_step
            && can_climb_out
            && wet.body
            && state.axes.y > 0.0
            && let Some(to) = water_climb(
                o,
                &config,
                &terrain,
                meets,
                wet,
                accepted,
                tangent_heading(state.heading, o.up_at(accepted)),
                face,
            )
        {
            state.climb = Some(Climb {
                from: accepted,
                to,
                t: 0.0,
            });
            position.0 = accepted;
            ground.previous = accepted;
            ground.grounded = false;
            ground.on = None;
            ground.on_deck = None;
            velocity.0 = Vec3::ZERO;
            continue;
        }
        // The eye probe has the last word: a swimmer is never grounded, so
        // gravity keeps acting and the standing jump stays out of reach.
        let submerged = wet.eyes;
        position.0 = accepted;
        ground.previous = accepted;
        ground.grounded = grounded && !submerged;
        // The piece the feet are on.
        let on = if ground.grounded {
            footprint_in(
                &terrain,
                meets,
                world_point(o, accepted),
                config.step_height,
            )
            .on
        } else {
            None
        };
        // A ship's deck left (`vehicle-yards` 11.4, as the cog's was): its
        // rise or fall into the walker's own, its way along the ground kept
        // as drift until the feet are down.
        if on != ground.on
            && let Some(deck) = motion(ground.on)
        {
            let way = deck.velocity_at(accepted, time.delta_secs());
            let up = o.up_at(accepted);
            velocity.0 += up * way.dot(up);
            ground.drift = way - up * way.dot(up);
        }
        if ground.grounded {
            ground.drift = Vec3::ZERO;
        }
        // Its place on a deck, moved only when the walker moved on it by
        // more than a step's rounding.
        ground.on_deck = motion(on).map(|deck| {
            let feet = accepted - o.up_at(accepted) * (HALF_HEIGHT + CONTACT_SKIN);
            let local = deck.now.local(feet);
            match ground.on_deck.filter(|_| ground.on == on) {
                Some(kept) if kept.distance(local) < 2e-3 => kept,
                _ => local,
            }
        });
        ground.on = on;
    }
}

/// Where a walker in the water at `at`, pressing along `heading` into the face
/// whose normal is `face` (pointing back at it), climbs to: the centre of a
/// body standing on the ledge past the face, or `None` where the rule
/// (`swimming` 4) says it stays in the water.
#[allow(clippy::too_many_arguments)]
fn water_climb(
    o: &SimOrigin,
    config: &WalkingConfig,
    terrain: &PlanetContact,
    meets: Meets,
    wet: WaterState,
    at: Vec3,
    heading: Vec3,
    face: Vec3,
) -> Option<Vec3> {
    if heading.dot(-face) < config.water_climb_facing {
        return None;
    }
    // `at` and the answer are local (`world-frames`).
    let feet = (o.radius_at(at) - HALF_HEIGHT as f64) as f32;
    let surface = feet + wet.depth;
    // Standing on the bed: the wader's own test, over its feet.
    let on_bed = feet
        - footprint_in(terrain, meets, world_point(o, at), config.step_height).support
        < CONTACT_SKIN + 0.05;
    let wading = on_bed && wet.wading(config);
    // The ledge's top, looked for from above the highest a climb may reach:
    // a column answers the floor at or below the point asked.
    let look = (surface + config.water_climb_m).max(feet + config.water_climb_wade_m) + 0.05;
    let over = at + heading * config.water_climb_forward_m;
    let ledge = footprint_in(
        terrain,
        meets,
        world_point(o, o.with_radius(over, (look + HALF_HEIGHT) as f64)),
        config.step_height,
    );
    let top = ledge.support;
    let climbs_over_surface = top >= surface - 0.1 && top - surface <= config.water_climb_m;
    let climbs_over_feet = wading && top - feet <= config.water_climb_wade_m;
    // A step in the bed still under the water (`swimming` 5): the feet meet
    // it, so it is measured from them, as a wader's bank is.
    let steps_under_water = top < surface - 0.1 && top - feet <= config.water_climb_wade_m;
    if top - feet <= 0.03
        || top - feet > config.water_climb_reach_m
        || !(climbs_over_surface || climbs_over_feet || steps_under_water)
    {
        return None;
    }
    // Room to stand there, and to rise to it where the walker is.
    let to = o.with_radius(over, top as f64 + (CONTACT_SKIN + HALF_HEIGHT) as f64);
    let standing = footprint_in(terrain, meets, world_point(o, to), config.step_height);
    if (standing.support - top).abs() > 0.05
        || !headroom(standing.support, standing.ceiling)
        || meets.holds(world_point(o, to))
    {
        return None;
    }
    let to_radius = o.radius_at(to);
    let risen = o.with_radius(at, to_radius);
    let rising = footprint_in(terrain, meets, world_point(o, at), config.step_height);
    if rising
        .ceiling
        .is_some_and(|c| (c as f64) < to_radius + (HALF_HEIGHT + CONTACT_SKIN) as f64)
        || meets.holds(world_point(o, risen))
    {
        return None;
    }
    Some(to)
}

/// The walker's physics `Position` at the last two fixed steps
/// (`movement-smoothness` design 6.5), in physics space, which never
/// rebases. The camera is drawn between them.
#[derive(Component, Clone, Copy, Debug)]
pub struct StepHistory {
    pub previous: Vec3,
    pub current: Vec3,
}

/// Whether the walking camera is drawn between physics steps (design 6.5).
/// On in play; a `--capture` steps one physics step a frame, so it has no
/// beat to smooth and draws the step itself, as it always has.
#[derive(Resource, Clone, Copy, Debug)]
pub struct DrawBetweenSteps(pub bool);

impl Default for DrawBetweenSteps {
    fn default() -> Self {
        Self(true)
    }
}

/// A step longer than this is a teleport, drawn where it lands, never as a
/// glide: a walker's fastest step at 60 Hz is a fraction of a metre.
pub const STEP_SNAP_M: f32 = 2.0;

impl StepHistory {
    /// Where to draw the body this frame, `alpha` of a step past `previous`.
    /// A `position` other than the last step's was moved outside the fixed
    /// loop (respawn, restore, climb-out, boarding): the history snaps to it.
    pub fn drawn(&mut self, position: Vec3, alpha: f32) -> Vec3 {
        if position != self.current || self.previous.distance(self.current) > STEP_SNAP_M {
            self.previous = position;
            self.current = position;
            return position;
        }
        self.previous.lerp(self.current, alpha.clamp(0.0, 1.0))
    }
}

/// Keep the last two steps' positions, after each fixed step.
fn record_step(mut walkers: Query<(&Position, &mut StepHistory), With<Walker>>) {
    for (position, mut history) in &mut walkers {
        history.previous = history.current;
        history.current = position.0;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn follow_walker(
    mut state: ResMut<WalkingState>,
    mut readout: ResMut<WalkingReadout>,
    frame: Option<Res<crate::planet::PlanetRenderFrame>>,
    (fixed, between): (Option<Res<Time<Fixed>>>, Option<Res<DrawBetweenSteps>>),
    mut walkers: Query<
        (
            &Position,
            &LinearVelocity,
            &GroundState,
            Option<&mut StepHistory>,
        ),
        With<Walker>,
    >,
    mut cameras: Query<&mut Transform, With<WalkingCamera>>,
    space: crate::SimSpace,
    time: Res<Time>,
    mut step_ease: Local<(Option<f64>, f32)>,
    view: Option<Res<crate::build_view::BuildView>>,
    seated: Option<Res<SeatedEye>>,
    lift: Option<Res<crate::roads::planner::PlannerLift>>,
) {
    let o = space.origin();
    readout.active = state.active;
    if !state.active {
        return;
    }
    let Ok((position, velocity, ground, history)) = walkers.single_mut() else {
        return;
    };
    let up = o.up_at(position.0);
    state.transport_up(up);
    // The body between its last two physics steps, by how far the fixed
    // clock has run past the last one: the position only. The look below
    // is this frame's raw mouse.
    let alpha = match between {
        Some(b) if !b.0 => 1.0,
        _ => fixed.map_or(1.0, |f| f.overstep_fraction()),
    };
    let body = history.map_or(position.0, |mut h| h.drawn(position.0, alpha));
    let drawn_up = o.up_at(body);
    // A step climbed is eased, not snapped (owner, 2026-11-19: "make sure
    // autostep lerps instead of isntant snap"): the rise of a grounded step
    // up is taken off the eye and given back over a tenth of a second. The
    // body and the look are untouched; a jump or a fall is not a step.
    let radius = o.radius_at(body);
    let (last, lag) = &mut *step_ease;
    if let Some(was) = *last {
        let rise = (radius - was) as f32;
        if ground.grounded && (STEP_EASE_MIN_M..STEP_EASE_MAX_M).contains(&rise) {
            *lag += rise;
        }
    }
    *last = Some(radius);
    *lag *= (-time.delta_secs() / STEP_EASE_S).exp();
    if *lag < 0.005 {
        *lag = 0.0;
    }
    let lag = *lag;
    for mut camera in &mut cameras {
        // The body drawn between physics steps and the current mouse
        // orientation: no easing of the look, head bob, follow spring, or
        // dependence on the body's angular velocity.
        // Render space: the physics-space eye less the render origin, in
        // f64 before the cast (`movement-smoothness` design 6.3).
        let eye = match seated.as_ref().and_then(|s| s.0) {
            // Sat or lying: the seat's eye, from the planet point in f64.
            Some(at) => o.to_local(pbd_core::world_frame::WorldPos::new(o.frame, at)),
            None => body + drawn_up * (EYE_HEIGHT - HALF_HEIGHT - lag),
        };
        camera.translation = frame.as_deref().map_or(eye, |frame| {
            crate::render_origin::render_from_physics(frame, eye)
        });
        camera.rotation = state.rotation();
        // The road planner's lifted view (`townsfolk` design 42n): the eye
        // eased up and back, the look the player's own raw look tipped
        // down; picking casts from this eye. Off, nothing changes.
        if let Some(lift) = lift.as_deref().filter(|l| l.lifted())
            && seated.as_ref().and_then(|s| s.0).is_none()
        {
            let forward = state.rotation() * Vec3::NEG_Z;
            let (offset, tilt) = lift.offset(drawn_up, forward);
            // Never past straight down.
            let tilt = tilt.min((state.pitch + 1.55).max(0.0));
            camera.translation += offset;
            camera.rotation = state.rotation() * Quat::from_rotation_x(-tilt);
        }
        // Architecture mode's camera in the walker's place (design B9);
        // off, the walker's own is written above, exactly as it was.
        if let Some(view) = view.as_deref().filter(|v| v.on)
            && let Some(shown) =
                view.shown_transform(frame.as_deref().map_or(DVec3::ZERO, |f| f.center))
        {
            camera.translation = shown.translation;
            camera.rotation = shown.rotation;
        }
    }
    let (latitude_deg, longitude_deg) = pbd_core::geo::lat_lon(up).degrees();
    *readout = WalkingReadout {
        active: true,
        captured: state.captured,
        grounded: ground.grounded,
        sprinting: state.sprinting,
        speed: velocity.0.length(),
        altitude: (o.radius_at(position.0) - (HALF_HEIGHT + planet_radius()) as f64) as f32,
        latitude_deg,
        longitude_deg,
    };
}

/// E10 pinned: a pool, a flowing cell and a beach under high water are
/// swum to their own surfaces; a dry cave under the sea is not.
/// `movement-smoothness` design 6.5: the camera is drawn between the last
/// two physics steps, and a teleport snaps.
#[cfg(test)]
mod step_history_tests {
    use super::*;

    #[test]
    fn the_body_is_drawn_between_steps_and_a_teleport_snaps() {
        let a = Vec3::new(0.0, 4801.0, 0.0);
        let b = a + Vec3::X * 0.1;
        let mut h = StepHistory {
            previous: a,
            current: b,
        };
        assert_eq!(h.drawn(b, 0.0), a);
        assert!((h.drawn(b, 0.5) - (a + Vec3::X * 0.05)).length() < 1e-4);
        assert_eq!(h.drawn(b, 1.0), b);
        // Moved outside the fixed loop: drawn where it is, history reset.
        let far = a + Vec3::Z * 30.0;
        assert_eq!(h.drawn(far, 0.25), far);
        assert_eq!((h.previous, h.current), (far, far));
        // A step longer than a teleport's limit is not glided either.
        let mut h = StepHistory {
            previous: a,
            current: a + Vec3::X * (STEP_SNAP_M + 1.0),
        };
        assert_eq!(h.drawn(h.current, 0.5), h.current);
    }

    /// A walk at a steady speed with 0, 1 or 2 physics steps a frame: drawn
    /// between steps, the camera's speed frame by frame is the walk's, not a
    /// beat of one step and two.
    #[test]
    fn a_steady_walk_draws_at_a_steady_speed() {
        let step = 1.0 / 60.0;
        let speed = 5.0;
        let mut h = StepHistory {
            previous: Vec3::ZERO,
            current: Vec3::ZERO,
        };
        let (mut physics_t, mut accumulated) = (0.0f32, 0.0f32);
        let mut position = Vec3::ZERO;
        let mut last: Option<Vec3> = None;
        // Frames of 13 to 21 ms, as the trace saw.
        for i in 0..240 {
            let dt = [0.013, 0.021, 0.0167, 0.009, 0.019][i % 5];
            accumulated += dt;
            while accumulated >= step {
                accumulated -= step;
                physics_t += step;
                position = Vec3::X * speed * physics_t;
                h.previous = h.current;
                h.current = position;
            }
            let drawn = h.drawn(position, accumulated / step);
            if let Some(last) = last
                && i > 2
            {
                let v = (drawn.x - last.x) / dt;
                assert!((v - speed).abs() < 0.05, "frame {i}: {v} m/s");
            }
            last = Some(drawn);
        }
    }
}

#[cfg(test)]
mod swim_tests {
    use super::swim_surface;

    const R: f32 = 4800.0;

    #[test]
    fn the_walker_swims_in_a_pool_a_flowing_cell_and_the_sea() {
        let sea = R;
        // The sheet half a metre under sea level (`no-tides`: one level).
        let sheet = R - 0.5;
        // A pool on a hill, water to 52 m: its own surface.
        assert_eq!(
            swim_surface(true, Some(R + 52.0), sheet, sea, R + 50.0, true),
            Some(R + 52.0)
        );
        // A flowing cell at level 3 tops at 3.5/8 of its layer.
        let flowing = R + 30.0 + 3.5 / 8.0;
        assert_eq!(
            swim_surface(true, Some(flowing), sheet, sea, R + 29.0, true),
            Some(flowing)
        );
        // The sea's own water in the column: the sheet, not the layer.
        assert_eq!(
            swim_surface(true, Some(R), sheet, sea, R - 3.0, true),
            Some(sheet)
        );
        // A beach half a metre up, dry in its column: dry.
        assert_eq!(swim_surface(true, None, sheet, sea, R + 0.5, true), None);
        // A cavern the sea reaches, its floor under the sheet: swum to it.
        assert_eq!(
            swim_surface(true, None, sheet, sea, R - 2.0, true),
            Some(sheet)
        );
        // A dry cave below sea level under rock: dry, whatever the sea.
        assert_eq!(swim_surface(true, None, sheet, sea, R - 20.0, false), None);
        // Off the tier: the height field's sea to the sheet.
        assert_eq!(
            swim_surface(false, None, sheet, sea, R - 1.0, true),
            Some(sheet)
        );
        assert_eq!(swim_surface(false, None, sheet, sea, R + 0.5, true), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new world never starts in a tree (overnight pass 2: the tundra
    /// start stood the player in a crown). The generator's answer agrees with
    /// the streamed records, and the open ground found beside a trunk has no
    /// tree on or beside its cell in them either.
    #[test]
    fn a_start_beside_a_tree_moves_to_open_ground() {
        let table = &crate::planet::terrain_config().trees;
        let sea = crate::planet::terrain::planet_radius();
        let mut checked = 0;
        for anchor in [
            Vec3::new(0.3, 0.2, 1.0),
            Vec3::new(-0.5, 0.1, 0.8),
            Vec3::new(0.7, 0.4, -0.2),
            Vec3::new(0.1, -0.3, 0.9),
            // The tundra start that stood the player in a crown.
            pbd_core::geo::direction(pbd_core::geo::LatLon {
                lat: (-64.559_f32).to_radians(),
                lon: 28.444_f32.to_radians(),
            }),
        ] {
            let anchor = anchor.normalize();
            let (fine, contact) = crate::planet::test_ground(anchor);
            let records = fine.set.finest_records();
            let grows = |d: Vec3| {
                contact.finest_cell(d).is_some_and(|i| {
                    let r = &records[i];
                    pbd_core::flora::grows_tree(table, r.spare[0], r.metadata[1])
                })
            };
            let Some(trunk) = records
                .iter()
                .filter(|r| pbd_core::flora::grows_tree(table, r.spare[0], r.metadata[1]))
                .map(|r| Vec3::from_slice(&r.direction_height[..3]).normalize())
                .find(|d| d.angle_between(anchor) * sea < 60.0)
            else {
                continue;
            };
            assert!(
                tree_near(None, trunk),
                "the generator sees the records' tree"
            );
            assert!(tree_near(Some(&contact), trunk), "and the records do");
            assert!(trunk_clearance(Some(&contact), trunk) < 0.5);
            let open = open_ground_near(&contact, 0.0, trunk);
            assert_eq!(
                new_world_up(&contact, 0.0, trunk, true),
                open,
                "an exact start takes the same rule"
            );
            let clear = trunk_clearance(Some(&contact), open);
            assert!(clear >= 4.0, "a crown's width off any trunk: {clear} m");
            assert!(!grows(open), "no tree in the records there");
            checked += 1;
        }
        assert!(checked > 0, "no anchor stood a tree");
    }

    /// A fall's water is measured to its bed, not over the feet: a body
    /// just wet over three layers of water reads three (run 9).
    #[test]
    fn the_water_is_measured_down_to_its_bed() {
        let step = crate::planet::terrain::ELEVATION_STEP;
        let bed = 100.0 - 3.0 * step;
        let solid = |r: f32| Some(r < bed);
        let depth = water_to_bed(100.0, 99.95, 0.0, solid);
        assert!((depth - 3.0 * step).abs() < 1e-3, "{depth}");
        // The bed is the solid layer's top wherever the feet are within a
        // layer (run 10: feet a layer's fraction off read half a layer short).
        for feet in [99.95, 99.6, 99.3, 99.05] {
            let depth = water_to_bed(100.0, feet, 0.0, solid);
            assert!((depth - 3.0 * step).abs() < 1e-3, "feet {feet}: {depth}");
        }
        // Off the tier the height field's floor is the bed.
        assert_eq!(water_to_bed(100.0, 99.9, 96.0, |_| None), 4.0);
        // Standing on the bed: only the water over the feet.
        assert!(water_to_bed(100.0, 99.5, 0.0, |r| Some(r < 99.0)) < 1.01);
    }

    /// The sea's water is counted from its cells' top, the sea's level, not
    /// from the sheet drawn under it (run 10): a sea two layers deep is two
    /// layers, and a pool keeps its own level.
    #[test]
    fn the_seas_depth_is_counted_from_its_level_not_the_drawn_sheet() {
        let (sheet, sea) = (99.6, 100.0);
        assert_eq!(water_cells_top(sheet, sheet, sea), sea);
        assert_eq!(
            water_cells_top(103.0, sheet, sea),
            103.0,
            "a pool above the sea"
        );
        let solid = |r: f32| Some(r < 98.0);
        let depth = water_to_bed(water_cells_top(sheet, sheet, sea), 99.0, 0.0, solid);
        assert!((depth - 2.0).abs() < 1e-3, "{depth}");
        assert_eq!(
            (depth / crate::planet::terrain::ELEVATION_STEP + 1e-3).floor(),
            2.0
        );
    }
    use crate::{CelestialScene, flight_view::FlightViewPlugin};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn app() -> App {
        app_with_terrain(PlanetContact::test_planet(5))
    }

    #[test]
    fn two_layers_of_water_are_waded_and_deeper_is_not() {
        let config = WalkingConfig::default();
        let at = |depth: f32| WaterState {
            body: depth > config.water_body_check_height,
            eyes: depth > EYE_HEIGHT,
            depth,
        };
        assert!(at(1.0).wading(&config), "one layer deep is waded");
        assert!(at(0.6).wading(&config));
        assert!(!at(0.3).wading(&config), "ankle deep is dry to the body");
        assert!(at(1.4).wading(&config), "one and a half layers is waded");
        assert!(
            at(2.0).wading(&config),
            "two layers is waded, eyes under or not"
        );
        assert!(!at(2.5).wading(&config), "past two layers is swum");
    }

    fn app_with_terrain(terrain: PlanetContact) -> App {
        let spawn = FlightViewConfig::default().spawn_direction;
        app_with_terrain_at(terrain, spawn)
    }

    fn app_with_terrain_at(terrain: PlanetContact, spawn_direction: Vec3) -> App {
        let mut app = crate::headless_app();
        app.insert_resource(terrain)
            .insert_resource(crate::config::WaterSettings::default())
            .insert_resource(CelestialScene::planet_at_origin(
                planet_radius() as f64,
                1.0,
            ))
            .insert_resource(FlightViewConfig {
                minimum_clearance: EYE_HEIGHT,
                spawn_direction,
                ..default()
            })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .add_plugins((FlightViewPlugin, WalkingPlugin));
        app.finish();
        app.cleanup();
        app.update();
        app
    }

    /// A new world made while another is open (`new-world-arrival`): the
    /// walker of a world opened somewhere else stands, on arrival, exactly
    /// where a launch into a new world stands it, and the reset key returns
    /// there; not where the last world's player was.
    #[test]
    fn a_new_world_starts_at_the_new_world_spawn_not_the_last_worlds_pose() {
        let spawn = FlightViewConfig::default().spawn_direction;
        let fresh = app_with_terrain_at(PlanetContact::test_planet(5), spawn);
        let fresh_at = {
            let body = fresh.world().resource::<WalkingState>().body;
            fresh.world().entity(body).get::<Position>().unwrap().0
        };
        // A world opened round somewhere else, as a saved pose opens one.
        let elsewhere = Quat::from_rotation_y(0.4) * Quat::from_rotation_z(-0.3) * spawn;
        let mut app = app_with_terrain_at(PlanetContact::test_planet(5), elsewhere);
        let body = app.world().resource::<WalkingState>().body;
        let was = app.world().entity(body).get::<Position>().unwrap().0;
        assert!(
            was.normalize().angle_between(fresh_at.normalize()) > 0.1,
            "the last world's walker stands elsewhere"
        );
        arrive_new(app.world_mut(), spawn);
        let now = app.world().entity(body).get::<Position>().unwrap().0;
        assert!(
            now.normalize().angle_between(fresh_at.normalize()) < 1e-4,
            "the new world's walker stands at the new-world spawn: {now} against {fresh_at}"
        );
        let spawn_now = app.world().resource::<WalkingState>().spawn_direction;
        assert!(
            spawn_now.angle_between(fresh.world().resource::<WalkingState>().spawn_direction)
                < 1e-5
        );
    }

    /// `survival-mode` design 15: a NEW Survival world's first arrival
    /// starts near fresh water where any is in reach; an Explorer world's
    /// does not move; and a world already played reopens at its own saved
    /// pose, its spawn untouched, whatever its mode.
    #[test]
    fn a_new_survival_world_starts_near_fresh_water_and_an_old_worlds_spawn_never_moves() {
        let spawn = FlightViewConfig::default().spawn_direction;
        let explorer = {
            let mut app = app_with_terrain_at(PlanetContact::test_planet(5), spawn);
            app.insert_resource(crate::saves::WorldSave::memory_only());
            arrive_new(app.world_mut(), spawn);
            app.world().resource::<WalkingState>().spawn_direction
        };
        let plain = {
            let app = app_with_terrain_at(PlanetContact::test_planet(5), spawn);
            let ground = app.world().resource::<PlanetContact>();
            new_world_up(ground, planet_radius(), spawn, false)
        };
        assert!(
            explorer.angle_between(plain) < 1e-5,
            "Explorer's start is today's"
        );
        let mut app = app_with_terrain_at(PlanetContact::test_planet(5), spawn);
        let mut save = crate::saves::WorldSave::memory_only();
        save.identity.mode = Some(pbd_core::survival::WorldMode::Survival);
        app.insert_resource(save);
        // A world already played: its saved pose, and its spawn, stand.
        let body = app.world().resource::<WalkingState>().body;
        let spawn_was = app.world().resource::<WalkingState>().spawn_direction;
        let pose_at = plain * (planet_radius() + 40.0);
        restore(
            app.world_mut(),
            RestoredPose {
                position: pose_at,
                heading: Vec3::Z,
                pitch: 0.0,
            },
        );
        assert_eq!(
            app.world().resource::<WalkingState>().spawn_direction,
            spawn_was,
            "reopening never moves a spawn"
        );
        let o = crate::sim_origin::origin_of(app.world());
        let stood = o.query_point(app.world().entity(body).get::<Position>().unwrap().0);
        assert!(
            stood.normalize().angle_between(plain) < 1e-4,
            "at its own pose"
        );
        // A new Survival world: near fresh water, or today's start where
        // none is in reach.
        arrive_new(app.world_mut(), spawn);
        let started = app.world().resource::<WalkingState>().spawn_direction;
        let cfg = crate::planet::terrain_config();
        let fresh = |d: Vec3| pbd_core::planet_gen::fresh_water_at(cfg, d);
        let near = (0..=10).any(|k| {
            let r = k as f32 * 15.0 / cfg.radius_m;
            (0..24).any(|i| {
                let t = i as f32 / 24.0 * std::f32::consts::TAU;
                let a = started.any_orthonormal_vector();
                let b = started.cross(a);
                fresh((started * r.cos() + (a * t.cos() + b * t.sin()) * r.sin()).normalize())
            })
        });
        assert!(
            near || started.angle_between(plain) < 1e-5,
            "{started} {plain}"
        );
    }

    /// `player-building` design B9: architecture mode puts the camera over
    /// the site and the walker reads nothing under it, though W is held and
    /// the mouse moves; leaving it, the camera is the walker's exactly as it
    /// was, eye and look, on the same frame.
    #[test]
    fn architecture_mode_gives_the_walkers_camera_back_exactly() {
        use crate::build_view::BuildView;
        let mut app = app();
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        for _ in 0..180 {
            app.update();
        }
        let camera = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query_filtered::<&Transform, With<WalkingCamera>>();
            *q.single(app.world()).unwrap()
        };
        let before = camera(&mut app);
        let view_before = app.world().resource::<WalkingState>().view();
        let body = app.world().resource::<WalkingState>().body;
        let at_before = app.world().entity(body).get::<Position>().unwrap().0;
        let frame = app
            .world()
            .get_resource::<crate::planet::PlanetRenderFrame>()
            .cloned();
        let eye = crate::render_origin::local_of(frame.as_ref(), before.translation);
        let site = eye + before.forward().as_vec3() * 8.0;
        let mut view = BuildView::default();
        view.enter(
            site.as_dvec3(),
            pbd_core::column::layer_at(site.length() - planet_radius()).unwrap_or(0) as u16,
            before.forward().as_vec3().as_dvec3(),
            eye.as_dvec3(),
            site.as_dvec3(),
        );
        app.insert_resource(view);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        for _ in 0..90 {
            app.world_mut()
                .resource_mut::<AccumulatedMouseMotion>()
                .delta = Vec2::new(30.0, 12.0);
            app.world_mut().resource_mut::<BuildView>().step(1.0 / 60.0);
            app.update();
        }
        let over = camera(&mut app);
        assert!(
            over.translation.distance(before.translation) > 10.0,
            "the camera is up and back over the site"
        );
        assert_eq!(
            app.world().resource::<WalkingState>().view(),
            view_before,
            "the walker did not turn"
        );
        let at = app.world().entity(body).get::<Position>().unwrap().0;
        assert!(at.distance(at_before) < 0.01, "nor walk: {at} {at_before}");
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::ZERO;
        app.world_mut().resource_mut::<BuildView>().leave();
        app.update();
        let back = camera(&mut app);
        assert!(
            back.translation.distance(before.translation) < 1e-3,
            "the eye: {} against {}",
            back.translation,
            before.translation
        );
        assert!(
            back.rotation.dot(before.rotation).abs() > 1.0 - 1e-6,
            "the look"
        );
        assert!(
            app.world().resource::<WalkingState>().captured,
            "the pointer handed back to the walker"
        );
    }

    /// `player-building` design B11: a double-click in architecture mode
    /// sets the walker down where the cursor came down on the ground,
    /// facing the build camera's way, and leaves the mode; the camera is the
    /// walker's again, at its eye over that point.
    #[test]
    fn a_double_click_in_architecture_mode_walks_there() {
        use crate::build_view::{BuildView, walk_there};
        let mut app = app();
        for _ in 0..120 {
            app.update();
        }
        let body = app.world().resource::<WalkingState>().body;
        let origin = crate::sim_origin::origin_of(app.world());
        let at = app.world().entity(body).get::<Position>().unwrap().0;
        let here = origin.to_world(at).pos.as_vec3();
        let up = here.normalize();
        let east = Vec3::Y.cross(up).normalize_or(up.any_orthonormal_vector());
        // Twelve metres off, on the ground there.
        let there_dir = (here + east * 12.0).normalize();
        let ground = app
            .world()
            .resource::<PlanetContact>()
            .sample(there_dir)
            .floor_radius;
        let feet = there_dir * ground;
        let mut view = BuildView::default();
        view.enter(
            here.as_dvec3(),
            0,
            east.as_dvec3(),
            here.as_dvec3(),
            feet.as_dvec3(),
        );
        let heading = view.heading;
        app.insert_resource(view);
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        walk_there(app.world_mut(), feet, heading.as_vec3());
        for _ in 0..30 {
            app.update();
        }
        assert!(!app.world().resource::<BuildView>().on, "the mode is left");
        let origin = crate::sim_origin::origin_of(app.world());
        let now = app.world().entity(body).get::<Position>().unwrap().0;
        let now = origin.to_world(now).pos.as_vec3();
        let below = now.length() - HALF_HEIGHT - ground;
        let along = (now.normalize() - there_dir).length() * ground;
        assert!(along < 0.2, "stood {along} m from where it was clicked");
        assert!(below.abs() < 0.2, "on the ground there: {below} m");
        let (look, _) = app.world().resource::<WalkingState>().view();
        let flat = (look - there_dir * look.dot(there_dir)).normalize();
        assert!(
            flat.dot(heading.as_vec3()) > 0.95,
            "facing the camera's way"
        );
    }

    #[test]
    fn default_walker_stands_on_rendered_ground_and_camera_is_at_eye_height() {
        let mut app = app();
        for _ in 0..180 {
            app.update();
        }
        let state = app.world().resource::<WalkingState>();
        assert!(state.active);
        assert!(!app.world().resource::<FlightInputState>().is_enabled());
        let body = app.world().entity(state.body);
        assert!(body.get::<GroundState>().unwrap().grounded);
        assert!(body.get::<LinearVelocity>().unwrap().0.length() < 0.01);
        let position = body.get::<Position>().unwrap().0;
        let support = app.world().resource::<PlanetContact>().sample(position);
        assert_eq!(support.water_depth, 0.0);
        assert!((position.length() - support.radius - HALF_HEIGHT - CONTACT_SKIN).abs() < 0.03);
        let mut cameras = app
            .world_mut()
            .query_filtered::<(&Camera, &Transform), With<WalkingCamera>>();
        let (camera, pose) = cameras.single(app.world()).unwrap();
        assert!(camera.is_active);
        assert!(
            (pose.translation.length() - support.radius - EYE_HEIGHT - CONTACT_SKIN).abs() < 0.03
        );
    }

    /// Put the walker at a direction and a radius, with nothing under way.
    fn place_at(app: &mut App, position: Vec3, grounded: bool) -> Entity {
        let walker = app.world().resource::<WalkingState>().body;
        app.world_mut().entity_mut(walker).insert((
            Position(position),
            Transform::from_translation(position),
            LinearVelocity::ZERO,
            GroundState {
                previous: position,
                grounded,
                on: None,
                drift: Vec3::ZERO,
                on_deck: None,
            },
        ));
        walker
    }

    /// A direction whose seabed is at least `depth` metres under the sheet.
    fn deep_water(terrain: &PlanetContact, depth: f32) -> Vec3 {
        let mut best = Vec3::Y;
        let mut deepest = 0.0_f32;
        for index in 0..4096 {
            let y = 1.0 - 2.0 * (index as f32 + 0.5) / 4096.0;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let a = std::f32::consts::PI * (3.0 - 5_f32.sqrt()) * index as f32;
            let direction = Vec3::new(r * a.cos(), y, r * a.sin());
            let sample = terrain.sample(direction).water_depth;
            // Version 7's trenches (`ocean-environments` B10) reach 140 m;
            // over one, leaving flight moves the walker 1.7 m sideways in
            // the first tick, which is written up there and not yet found.
            // The handoff is held here on the deepest open sea, as before.
            if sample > deepest && sample <= 126.0 {
                deepest = sample;
                best = direction;
            }
        }
        assert!(
            deepest >= depth,
            "the test planet has no water {depth} m deep; deepest is {deepest} m"
        );
        best
    }

    /// The sea was a wall: `resolve_ground` rejected any step whose footprint
    /// was wet, so the water could be looked at and never entered. This walks
    /// a walker at the surface straight out over deep water and asserts they
    /// travel, which they could not do at all before.
    #[test]
    fn a_walker_can_walk_into_the_sea_instead_of_being_held_at_the_waterline() {
        let mut app = app();
        let sheet = planet_radius()
            - app
                .world()
                .resource::<crate::config::WaterSettings>()
                .depth_offset_m;
        let direction = deep_water(app.world().resource::<PlanetContact>(), 4.0);
        let start = direction * (sheet + HALF_HEIGHT);
        let walker = place_at(&mut app, start, true);
        {
            let mut state = app.world_mut().resource_mut::<WalkingState>();
            state.heading = tangent_heading(Vec3::Y.cross(direction), direction);
            state.captured = true;
        }
        // Through the real input path: the state is rewritten from the keys
        // every frame, so a test that sets the axes directly tests nothing.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        for _ in 0..30 {
            app.update();
        }
        let now = app.world().entity(walker).get::<Position>().unwrap().0;
        let travelled = (now.normalize().dot(direction).clamp(-1.0, 1.0)).acos() * planet_radius();
        assert!(
            travelled > 1.0,
            "the walker went {travelled:.2} m into the sea"
        );
    }

    /// Leaving flight is the same body with gravity back: the walker starts
    /// with its eye where the ship's was, not grounded, and falls to the
    /// ground rather than being stood on it.
    #[test]
    fn toggling_to_walk_in_the_air_falls_rather_than_snapping() {
        let mut app = app();
        let direction = app.world().resource::<WalkingState>().spawn_direction;
        let ground = app
            .world()
            .resource::<PlanetContact>()
            .sample(direction)
            .floor_radius;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        assert!(!app.world().resource::<WalkingState>().active);
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::KeyR);
            keys.clear();
        }
        app.update();
        let ship_at = direction * (ground + 30.0);
        let mut ships = app
            .world_mut()
            .query_filtered::<&mut Position, With<PilotShip>>();
        for mut position in ships.iter_mut(app.world_mut()) {
            position.0 = ship_at;
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        let state = app.world().resource::<WalkingState>();
        assert!(state.active, "the second R should walk");
        let body = state.body;
        let eye =
            app.world().get::<Position>(body).unwrap().0.length() + (EYE_HEIGHT - HALF_HEIGHT);
        assert!(
            (eye - (ground + 30.0)).abs() < 1.5,
            "the eye should stay where the ship was: {eye:.1} vs {:.1}",
            ground + 30.0
        );
        assert!(
            !app.world().get::<GroundState>(body).unwrap().grounded,
            "nothing is underfoot thirty metres up"
        );
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::KeyR);
            keys.clear();
        }
        let mut lowest = f32::MAX;
        for _ in 0..600 {
            app.update();
            lowest = lowest.min(app.world().get::<Position>(body).unwrap().0.length());
        }
        let ground_state = app.world().get::<GroundState>(body).unwrap();
        assert!(ground_state.grounded, "the walker should have landed");
        assert!(
            lowest < ground + 2.0,
            "the walker never came down: lowest centre {lowest:.1} over ground {ground:.1}"
        );
    }

    /// Toggling from flight to walking over open water used to walk to the
    /// nearest land first, which was the only sane thing while the sea was a
    /// wall. It is not now, and it snapped a pilot over the ocean to a shore
    /// they were nowhere near. The walker starts where the ship is and falls
    /// into the water.
    #[test]
    fn toggling_to_walk_over_the_sea_lands_in_the_water_not_on_a_shore() {
        let mut app = app();
        let sheet = planet_radius()
            - app
                .world()
                .resource::<crate::config::WaterSettings>()
                .depth_offset_m;
        let direction = deep_water(app.world().resource::<PlanetContact>(), 4.0);
        // Fly first, then park the ship over deep water and press R.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        assert!(
            !app.world().resource::<WalkingState>().active,
            "the first R should fly"
        );
        {
            // The harness has no input clear system: a press stays "just
            // pressed" until it is cleared by hand.
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::KeyR);
            keys.clear();
        }
        app.update();
        assert!(
            !app.world().resource::<WalkingState>().active,
            "a cleared R must not toggle again"
        );
        let ship_at = direction * (sheet + 30.0);
        let mut ships = app
            .world_mut()
            .query_filtered::<&mut Position, With<PilotShip>>();
        for mut position in ships.iter_mut(app.world_mut()) {
            position.0 = ship_at;
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        let state = app.world().resource::<WalkingState>();
        assert!(state.active, "the second R should walk");
        let body = app.world().entity(state.body);
        let position = body.get::<Position>().unwrap().0;
        let drift = position.normalize().dot(direction).clamp(-1.0, 1.0).acos() * planet_radius();
        assert!(
            drift < 1.0,
            "the walker was moved {drift:.1} m away from the ship"
        );
        let eye = position.length() + (EYE_HEIGHT - HALF_HEIGHT);
        assert!(
            (eye - (sheet + 30.0)).abs() < 1.5,
            "the eye should stay where the ship was: {eye:.1} vs {:.1}",
            sheet + 30.0
        );
        assert!(!body.get::<GroundState>().unwrap().grounded);
        let body = state.body;
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::KeyR);
            keys.clear();
        }
        for _ in 0..600 {
            app.update();
        }
        let feet = app.world().get::<Position>(body).unwrap().0.length() - HALF_HEIGHT;
        assert!(
            feet < sheet + 1.0,
            "the walker should have fallen into the sea: feet at {feet:.2} against {sheet:.2}"
        );
        assert!(!app.world().get::<GroundState>(body).unwrap().grounded);
    }

    /// Treading (survival run 14): only from the bed with the eyes under
    /// in wading water; held while the bed stays within wading depth; ended
    /// by the head out with the feet down, or by deep water under the body.
    #[test]
    fn a_walker_on_the_bed_with_its_eyes_under_treads_until_its_head_is_out() {
        let config = WalkingConfig::default();
        let under = WaterState {
            body: true,
            eyes: true,
            depth: 1.9,
        };
        let out = WaterState {
            eyes: false,
            depth: 1.5,
            ..under
        };
        let wading = under.wading(&config);
        assert!(wading, "1.9 m over the feet is wading water");
        assert!(treads(false, under, wading, true, || 1.9, &config));
        // Not from a swim: a diver sinking through it is not stood on a bed.
        assert!(!treads(false, under, wading, false, || 1.9, &config));
        // Held while rising and hovering at the eye line over a shallow bed.
        assert!(treads(true, under, wading, false, || 1.9, &config));
        assert!(treads(true, out, true, false, || 1.9, &config));
        // Deep water under the body again: back to the reference's sinking.
        assert!(!treads(true, under, wading, false, || 3.5, &config));
        // Feet down, head out: stood on a shallower bed.
        assert!(!treads(true, out, true, true, || 1.5, &config));
        assert!(!treads(
            true,
            WaterState::default(),
            false,
            false,
            || 0.0,
            &config
        ));
    }

    /// The reference's water model, at its own numbers: sinking is drag
    /// limited rather than a free fall, holding the swim control rises, and a
    /// submerged walker is never grounded, so gravity never stops acting on
    /// them and the standing jump is out of reach.
    #[test]
    fn a_submerged_walker_sinks_to_a_terminal_speed_rises_on_the_control_and_is_never_grounded() {
        let mut app = app();
        let (sheet, config) = {
            let world = app.world();
            (
                planet_radius()
                    - world
                        .resource::<crate::config::WaterSettings>()
                        .depth_offset_m,
                *world.resource::<WalkingConfig>(),
            )
        };
        let direction = deep_water(app.world().resource::<PlanetContact>(), 4.0);
        // Two metres under the sheet: the eyes are well below it.
        let under = direction * (sheet - 2.0);
        let walker = place_at(&mut app, under, false);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 64.0,
        )));
        for _ in 0..90 {
            app.update();
            assert!(
                !app.world()
                    .entity(walker)
                    .get::<GroundState>()
                    .unwrap()
                    .grounded,
                "a submerged walker must never be grounded"
            );
        }
        let sinking = {
            let entity = app.world().entity(walker);
            let up = entity.get::<Position>().unwrap().0.normalize();
            entity.get::<LinearVelocity>().unwrap().0.dot(up)
        };
        // Terminal is -g_w/k with the water gravity and the drag rate; the
        // reference's numbers put it near -2.5 m/s on a 25 m/s^2 body.
        let gravity =
            pbd_core::gravity::SURFACE_GRAVITY_MPS2_PER_G as f32 * config.water_gravity_mult;
        let terminal = -gravity / config.water_drag_per_s;
        assert!(
            (sinking - terminal).abs() < 0.35 * terminal.abs(),
            "sinking at {sinking:.2} m/s against a terminal of {terminal:.2}"
        );

        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        for _ in 0..90 {
            app.update();
        }
        let rising = {
            let entity = app.world().entity(walker);
            let up = entity.get::<Position>().unwrap().0.normalize();
            entity.get::<LinearVelocity>().unwrap().0.dot(up)
        };
        let rise_terminal = (config.water_swim_force - gravity) / config.water_drag_per_s;
        assert!(
            rising > 0.0,
            "holding the swim control must rise: {rising:.2} m/s"
        );
        assert!(
            (rising - rise_terminal).abs() < 0.4 * rise_terminal,
            "rising at {rising:.2} m/s against a terminal of {rise_terminal:.2}"
        );
    }

    #[test]
    fn walking_mouse_is_immediate_and_movement_stays_tangent_when_looking_up() {
        let mut app = app();
        let original = app.world().resource::<WalkingState>().rotation();
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::new(280.0, -900.0);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        let ticks = app.world().resource::<crate::SimulationClock>().ticks;
        app.update();
        assert_eq!(
            app.world().resource::<crate::SimulationClock>().ticks,
            ticks
        );
        let rotation = app.world().resource::<WalkingState>().rotation();
        assert!(rotation.angle_between(original) > 1.0);
        let mut cameras = app
            .world_mut()
            .query_filtered::<&Transform, With<WalkingCamera>>();
        assert!(
            cameras
                .single(app.world())
                .unwrap()
                .rotation
                .angle_between(rotation)
                < 0.001
        );
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::ZERO;
        app.update();
        assert!(
            app.world()
                .resource::<WalkingState>()
                .rotation()
                .angle_between(rotation)
                < 0.001
        );
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        let body = app
            .world()
            .entity(app.world().resource::<WalkingState>().body);
        let velocity = body.get::<LinearVelocity>().unwrap().0;
        let up = body.get::<Position>().unwrap().0.normalize();
        assert!(
            velocity.dot(up).abs() < 0.02,
            "look changed walking altitude: {velocity:?}"
        );
        assert!((velocity.length() - 8.0).abs() < 0.05);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        app.update();
        let body = app
            .world()
            .entity(app.world().resource::<WalkingState>().body);
        assert!((body.get::<LinearVelocity>().unwrap().0.length() - 14.0).abs() < 0.05);
    }

    /// The column tier at a real cave: the walker settles on the CAVE floor
    /// rather than the surface far above it or the void far below, and a
    /// jump under the roof stops at the roof and comes back down.
    #[test]
    fn a_walker_stands_on_a_cave_floor_and_bumps_its_head_on_the_roof() {
        use pbd_core::column::layer_altitude;
        use std::sync::Arc;
        let settings = crate::config::ColumnSettings::default();
        let spawn = FlightViewConfig::default().spawn_direction;
        let mut terrain = PlanetContact::test_planet(5);
        let anchor = terrain.find_land_near(spawn);
        let set = Arc::new(crate::planet::lod::generate_fine(
            anchor,
            &settings,
            &pbd_core::edits::Edits::new(),
        ));
        terrain.set_fine(&set);
        // A chamber to stand in: the same pick the cave capture makes.
        let records = set.finest_records();
        let mut best: Option<(f32, Vec3, f32, f32)> = None;
        for (index, &slot) in set.columns.slots.iter().enumerate() {
            if slot == usize::MAX {
                continue;
            }
            let column = &set.columns.columns[slot];
            let runs = column.drawn_runs();
            let surface = layer_altitude(column.surface().unwrap()) + 1.0;
            for pair in runs.windows(2) {
                let floor = layer_altitude(pair[0].to);
                let roof = layer_altitude(pair[1].from);
                let buried = surface - roof;
                if (2.5..=12.0).contains(&(roof - floor))
                    && (4.0..=40.0).contains(&buried)
                    && best.is_none_or(|(had, _, _, _)| buried > had)
                {
                    let direction = Vec3::from_slice(&records[index].direction_height[..3]);
                    best = Some((buried, direction, floor, roof));
                }
            }
        }
        let (_, here, floor, roof) = best.expect("a chamber in the tier");
        let floor_radius = planet_radius() + floor;
        let roof_radius = planet_radius() + roof;
        let mut app = app_with_terrain_at(terrain, spawn);
        let body = place_at(&mut app, here * (floor_radius + 0.5 + HALF_HEIGHT), false);
        let mut ticks = 0;
        while !app.world().get::<GroundState>(body).unwrap().grounded && ticks < 120 {
            app.update();
            ticks += 1;
        }
        let feet = app.world().get::<Position>(body).unwrap().0.length() - HALF_HEIGHT;
        assert!(
            (feet - floor_radius).abs() < 0.03,
            "the walker must settle on the cave floor at {floor} m, not {:.2} m",
            feet - planet_radius()
        );
        // Jump, the way a player does: the input system clears a jump flag
        // set by hand, so the press has to be a press. The roof is under a
        // jump's reach, so the head meets it.
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        // And let go. Without an input plugin a press stays just-pressed, and
        // the walker jumped again the tick it landed: the trace showed a
        // clean hop to the roof, a landing on the floor at tick 49, and a
        // second hop.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Space);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear_just_pressed(KeyCode::Space);
        let mut highest_head = 0.0f32;
        for _ in 0..90 {
            app.update();
            let head = app.world().get::<Position>(body).unwrap().0.length() + HALF_HEIGHT;
            highest_head = highest_head.max(head);
        }
        assert!(
            highest_head <= roof_radius + 0.02,
            "the head reached {:.2} m over a roof at {roof} m",
            highest_head - planet_radius()
        );
        assert!(
            highest_head > floor_radius + 2.0 * HALF_HEIGHT + 0.2,
            "the jump must actually have left the floor"
        );
        let landed = app.world().get::<Position>(body).unwrap().0.length() - HALF_HEIGHT;
        assert!(app.world().get::<GroundState>(body).unwrap().grounded);
        assert!(
            (landed - floor_radius).abs() < 0.03,
            "and come back down onto the floor"
        );
    }

    /// `swimming` (found 2026-12-04): a body put 2.2 m into the ground, as a
    /// loaded pose can be, is lifted onto the ground over it on its first
    /// tick, and then walks. Before, every step was refused and it stood
    /// frozen at speed 0 whatever was held.
    #[test]
    fn a_walker_with_no_headroom_is_lifted_to_open_ground() {
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let up = flat.normalize();
        let surface = terrain.sample(up).floor_radius;
        let mut app = app_with_terrain_at(terrain, flat);
        let body = place_at(&mut app, up * (surface - 2.2 + HALF_HEIGHT), false);
        app.update();
        let feet = app.world().get::<Position>(body).unwrap().0.length() - HALF_HEIGHT;
        assert!(
            (feet - surface).abs() < 0.05,
            "feet {:.2} m from the ground after the first tick",
            feet - surface
        );
        {
            let mut state = app.world_mut().resource_mut::<WalkingState>();
            state.captured = true;
            state.scripted = true;
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let start = app.world().get::<Position>(body).unwrap().0;
        for _ in 0..60 {
            app.update();
        }
        let moved = app.world().get::<Position>(body).unwrap().0.distance(start);
        assert!(moved > 0.5, "the freed walker moved only {moved:.2} m");
    }

    /// The pushes out of a piece are tried shortest first, sideways and up
    /// alike (owner, 2026-12-04: "it should just build and push player").
    #[test]
    fn pushes_are_tried_shortest_first() {
        let pushes = push_offsets();
        let len = |p: &(f64, f64, f64)| (p.0 * p.0 + p.1 * p.1 + p.2 * p.2).sqrt();
        assert!(
            (len(&pushes[0]) - 0.25).abs() < 1e-9,
            "first push {:?}",
            pushes[0]
        );
        assert!(pushes.windows(2).all(|w| len(&w[0]) <= len(&w[1]) + 1e-9));
        assert!(pushes.iter().any(|p| p.2 == 0.0), "no sideways push");
    }

    /// The dig's look turn: 95% of the way at its time, the heading turned
    /// about up onto the block and the pitch down to it, and a whole second
    /// lands on it.
    #[test]
    fn the_dig_look_turns_onto_the_block() {
        let up = Vec3::Y;
        let heading = Vec3::NEG_Z;
        // A block to the right and below: 90 degrees round, 45 down.
        let toward = Vec3::new(1.0, -1.0, 0.0);
        let (h, p) = turn_look(heading, 0.0, up, toward, 0.15, 0.15);
        let yaw = heading.angle_between(h);
        assert!(
            (yaw / std::f32::consts::FRAC_PI_2 - 0.95).abs() < 0.01,
            "yaw {yaw}"
        );
        assert!(
            h.cross(heading).dot(up) < 0.0 || h.x > 0.0,
            "turned the wrong way"
        );
        assert!(
            (p / -std::f32::consts::FRAC_PI_4 - 0.95).abs() < 0.01,
            "pitch {p}"
        );
        let (h, p) = turn_look(heading, 0.0, up, toward, 0.15, 1.0);
        assert!(h.distance(Vec3::X) < 1e-3, "heading {h}");
        assert!((p + std::f32::consts::FRAC_PI_4).abs() < 1e-3, "pitch {p}");
    }

    /// A walker standing in the open is never lifted.
    #[test]
    fn free_standing_leaves_an_open_walker_alone() {
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let up = flat.normalize().as_dvec3();
        let surface = f64::from(terrain.sample(flat.normalize()).floor_radius);
        let at = up * (surface + f64::from(HALF_HEIGHT + CONTACT_SKIN));
        assert_eq!(free_standing(&terrain, Meets::default(), at, 0.6), None);
    }

    /// For a cell and each of its neighbours: whether the route model's
    /// query says a body standing there gets into the neighbour, against
    /// whether a walking body holding W toward the neighbour's middle gets
    /// there (bot-pathfinding 9.8, 9.9).
    fn assert_query_agrees(
        terrain: impl Fn() -> PlanetContact,
        spawn: Vec3,
        a: u32,
        towns: Vec<BuildingSolids>,
    ) {
        let t = terrain();
        let structures = Structures(towns.clone());
        let meets = Meets {
            towns: Some(&structures),
            ..Meets::default()
        };
        let query = WalkQuery::of(&t, meets);
        let da = pbd_core::cell_key::key_direction(a).unwrap();
        let layer_of = |d: Vec3| {
            let st = t.stand(d * (t.sample(d).floor_radius + 0.5));
            pbd_core::column::layer_at(st.floor_radius - planet_radius() + 0.01).unwrap() as u16
        };
        let la = layer_of(da);
        let ground = |p: Vec3, d: Vec3| {
            (p.as_dvec3().normalize() - d.as_dvec3().normalize()).length()
                * f64::from(planet_radius())
        };
        for b in pbd_core::roads::neighbours(a) {
            let db = pbd_core::cell_key::key_direction(b).unwrap();
            let answer = query.passes((a, la), (b, layer_of(db)));
            let mut app = app_with_terrain_at(terrain(), spawn);
            app.insert_resource(Structures(towns.clone()));
            place_walker(
                app.world_mut(),
                da,
                Some(Transform::IDENTITY.looking_to(db - da, da).rotation),
            );
            app.world_mut().resource_mut::<WalkingState>().captured = true;
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyW);
            let body = app.world().resource::<WalkingState>().body;
            let mut reached = false;
            for _ in 0..240 {
                app.update();
                let p = crate::sim_origin::origin_of(app.world())
                    .query_point(app.world().get::<Position>(body).unwrap().0);
                reached |= ground(p, db) < 0.8;
            }
            assert_eq!(
                answer.is_ok(),
                reached,
                "edge {a} to {b}: the query said {answer:?}, the walker got there {reached}"
            );
        }
    }

    /// A wall `length` m long and 3 m high through `centre`, along `along`.
    fn wall_through(
        terrain: &PlanetContact,
        centre: Vec3,
        along: Vec3,
        length: f32,
    ) -> BuildingSolids {
        use pbd_core::settlement::pieces::Frame;
        let up = centre.normalize();
        let z = (along - up * along.dot(up)).normalize();
        let x = z.cross(up).normalize();
        let frame = Frame {
            origin: up * terrain.sample(up).floor_radius,
            x,
            y: up,
            z,
        };
        BuildingSolids {
            frame,
            reach_m: length,
            solids: vec![pbd_core::settlement::pieces::Solid {
                outline: vec![
                    Vec2::new(-0.1, -length / 2.0),
                    Vec2::new(0.1, -length / 2.0),
                    Vec2::new(0.1, length / 2.0),
                    Vec2::new(-0.1, length / 2.0),
                ],
                y0: -1.0,
                y1: 3.0,
            }],
            roof_plan: Vec::new(),
            surfaces: Vec::new(),
            doors: Vec::new(),
            rooms: Default::default(),
            lights: Vec::new(),
            top_m: 3.0,
            furniture: Vec::new(),
        }
    }

    /// bot-pathfinding 9.8: a cell's six edges, one walled by a wall too
    /// long to slide round in the test's time.
    #[test]
    fn the_route_query_and_the_walker_agree_on_every_edge_of_a_cell() {
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let a = pbd_core::roads::nearest_key(flat).expect("a cell");
        let da = pbd_core::cell_key::key_direction(a).unwrap();
        let db = pbd_core::cell_key::key_direction(pbd_core::roads::neighbours(a)[0]).unwrap();
        let mid = (da + db).normalize();
        let across = (db - da).cross(mid);
        let wall = wall_through(&terrain, mid, across, 30.0);
        assert_query_agrees(|| PlanetContact::test_flat_land(5).0, flat, a, vec![wall]);
    }

    /// bot-pathfinding 9.9: at a wall corner (two walls meeting over the
    /// edge's middle, one across the edge and one along it), the query and
    /// the walker agree: the walker's slide and turned tries are the
    /// query's too.
    #[test]
    fn the_route_query_and_the_walker_agree_at_a_wall_corner() {
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let a = pbd_core::roads::nearest_key(flat).expect("a cell");
        let da = pbd_core::cell_key::key_direction(a).unwrap();
        let db = pbd_core::cell_key::key_direction(pbd_core::roads::neighbours(a)[0]).unwrap();
        let mid = (da + db).normalize();
        let x = (db - da).normalize();
        let across = x.cross(mid);
        // An L: one wall across the edge 3 m long, its end at the edge's
        // middle line, and one along the edge from there.
        let corner = (mid + across * (1.5 / planet_radius())).normalize();
        let leg = (mid + x * (1.5 / planet_radius())).normalize();
        let walls = vec![
            wall_through(&terrain, corner, across, 3.0),
            wall_through(&terrain, leg, x, 3.0),
        ];
        assert_query_agrees(|| PlanetContact::test_flat_land(5).0, flat, a, walls);
    }

    /// bot-pathfinding 9.9: in water (a pool's cell and its neighbours, the
    /// bank among them) the query and the swimming walker agree.
    #[test]
    fn the_route_query_and_the_walker_agree_in_water() {
        let pool = pool_rows_under(&[-2, -2], &[0, 0], false);
        let a = pbd_core::roads::nearest_key(pool.w).expect("a cell");
        let w = pool.w;
        let make = || pool_rows_under(&[-2, -2], &[0, 0], false).terrain;
        assert_query_agrees(make, w, a, Vec::new());
    }

    /// Slice 2a (`cities-in-the-world`): a town's wall stops the walker the
    /// way a rise it cannot step does, and its doorway lets the walker in.
    #[test]
    fn a_town_wall_stops_the_walker_and_its_doorway_lets_it_in() {
        use pbd_core::settlement::pieces::{BuildingSolids, Frame, Solid};
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let up = flat.normalize();
        let heading = up.any_orthonormal_vector();
        let frame = Frame {
            origin: up * terrain.sample(up).floor_radius,
            x: heading,
            y: up,
            z: heading.cross(up),
        };
        // A wall 3 m ahead, 0.2 m thick and 3 m high, across the heading,
        // with a 1 m doorway in its middle.
        let wall = |z0: f32, z1: f32| Solid {
            outline: vec![
                Vec2::new(2.9, z0),
                Vec2::new(3.1, z0),
                Vec2::new(3.1, z1),
                Vec2::new(2.9, z1),
            ],
            y0: 0.0,
            y1: 3.0,
        };
        let house = BuildingSolids {
            frame,
            reach_m: 8.0,
            solids: vec![wall(-6.0, -0.5), wall(0.5, 6.0)],
            roof_plan: Vec::new(),
            surfaces: Vec::new(),
            doors: Vec::new(),
            rooms: Default::default(),
            lights: Vec::new(),
            top_m: 3.0,
            furniture: Vec::new(),
        };
        let walk = |across: f32| {
            let mut app = app_with_terrain_at(PlanetContact::test_flat_land(5).0, flat);
            app.insert_resource(Structures(vec![house.clone()]));
            let start = frame.world(Vec3::new(0.0, 0.0, across)).normalize();
            place_walker(
                app.world_mut(),
                start,
                Some(Transform::IDENTITY.looking_to(heading, start).rotation),
            );
            app.world_mut().resource_mut::<WalkingState>().captured = true;
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyW);
            let body = app.world().resource::<WalkingState>().body;
            let mut furthest = f32::MIN;
            for _ in 0..150 {
                app.update();
                let p = app.world().get::<Position>(body).unwrap().0;
                furthest = furthest.max(frame.local(p).x);
            }
            furthest
        };
        let at_wall = walk(2.0);
        assert!(
            at_wall > 2.0 && at_wall < 2.9 - 0.3 + 0.05,
            "stopped at {at_wall} m, the wall's face at 2.9 m"
        );
        let through = walk(0.0);
        assert!(through > 4.0, "went in through the doorway to {through} m");
    }

    #[test]
    fn one_metre_fall_matches_tenebris_and_reports_the_old_gravity_baseline() {
        for (acceleration, height) in [(9.0_f32, 1.0_f32), (25.0, 1.0), (9.0, 6.0), (25.0, 6.0)] {
            let (terrain, flat) = PlanetContact::test_flat_land(5);
            let mut app = app_with_terrain_at(terrain, flat);
            app.world_mut().resource_mut::<CelestialScene>().gravity[0].gravity_g =
                acceleration as f64 / pbd_core::gravity::SURFACE_GRAVITY_MPS2_PER_G;
            let body = app.world().resource::<WalkingState>().body;
            let resting = app.world().get::<Position>(body).unwrap().0;
            let start = resting + resting.normalize() * height;
            app.world_mut().entity_mut(body).insert((
                Position(start),
                // Teleports must update Bevy's pose as well as Avian's pose,
                // just like place_walker; otherwise transform sync restores
                // the grounded spawn before the first physics tick.
                Transform::from_translation(start),
                LinearVelocity::ZERO,
                GroundState {
                    previous: start,
                    grounded: false,
                    on: None,
                    drift: Vec3::ZERO,
                    on_deck: None,
                },
            ));
            let mut ticks = 0;
            while !app.world().get::<GroundState>(body).unwrap().grounded && ticks < 120 {
                app.update();
                ticks += 1;
            }
            let elapsed = ticks as f32 / crate::FIXED_HZ as f32;
            let expected = (2.0 * height / acceleration).sqrt();
            println!(
                "fall {height} m at {acceleration} m/s²: {elapsed:.3} s ({ticks} ticks), analytic {expected:.3} s, landed {:.3} m off resting",
                app.world().get::<Position>(body).unwrap().0.length() - resting.length()
            );
            // Contact is caught by a swept test once a tick, so the reported
            // time carries the tick the walker crossed the floor in plus the
            // one it is resolved in. A six-metre fall at 25 m/s^2 arrives at
            // 17 m/s, which is 0.29 m of travel per tick: two ticks is the
            // granularity, not slack. The landing height below is exact and
            // is what proves nothing drifted.
            assert!(
                (elapsed - expected).abs() <= 2.0 / crate::FIXED_HZ as f32,
                "fell for {elapsed:.3} s against an analytic {expected:.3}"
            );
            assert!(
                (app.world().get::<Position>(body).unwrap().0.length() - resting.length()).abs()
                    < 0.03
            );
        }
    }

    #[test]
    fn walker_and_unassisted_ship_sample_the_same_banded_gravity() {
        use pbd_core::{
            DVec3,
            flight::{FlightInput, FlightLimits},
        };
        for radius_multiplier in [1.2, 1.6, 2.0] {
            let mut app = app();
            let walker = app.world().resource::<WalkingState>().body;
            let position = Vec3::Y * planet_radius() * radius_multiplier;
            app.world_mut().entity_mut(walker).insert((
                Position(position),
                Transform::from_translation(position),
                LinearVelocity::ZERO,
                GroundState {
                    previous: position,
                    grounded: false,
                    on: None,
                    drift: Vec3::ZERO,
                    on_deck: None,
                },
            ));
            let ship = crate::spawn_ship(
                app.world_mut(),
                position,
                crate::ShipController {
                    limits: FlightLimits {
                        acceleration: 80.0,
                        ..Default::default()
                    },
                    input: FlightInput {
                        inertial_dampeners: false,
                        ..Default::default()
                    },
                },
            );
            // The test compares forces at identical positions, not collision response.
            app.world_mut()
                .entity_mut(ship)
                .remove::<Collider>()
                .insert(Transform::from_translation(position));
            let gravity = app
                .world()
                .resource::<CelestialScene>()
                .gravity_at(position.as_dvec3());
            let expected = gravity.acceleration() / crate::FIXED_HZ;
            app.update();
            for body in [walker, ship] {
                let actual = app
                    .world()
                    .get::<LinearVelocity>(body)
                    .unwrap()
                    .0
                    .as_dvec3();
                assert!(
                    (actual - expected).length() < 1e-5,
                    "body={body:?}, actual={actual:?}, expected={expected:?}"
                );
            }
            if radius_multiplier == 2.0 {
                assert!(gravity.is_in_space());
                assert_eq!(expected, DVec3::ZERO);
            }
        }
    }

    #[test]
    fn jump_uses_avian_gravity_and_lands_without_held_key_bunny_hopping() {
        let mut app = app();
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        let body = app.world().resource::<WalkingState>().body;
        let start = app.world().get::<Position>(body).unwrap().0.length();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        // Bevy normally clears just_pressed at the end of an input frame.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear_just_pressed(KeyCode::Space);
        let mut peak = start;
        for _ in 0..210 {
            app.update();
            peak = peak.max(app.world().get::<Position>(body).unwrap().0.length());
        }
        assert!(
            (2.7..3.0).contains(&(peak - start)),
            "jump rise={}",
            peak - start
        );
        assert!(app.world().get::<GroundState>(body).unwrap().grounded);
        assert!((app.world().get::<Position>(body).unwrap().0.length() - start).abs() < 0.03);
    }

    #[test]
    fn walk_fly_handoff_keeps_ship_and_switches_only_one_camera_on() {
        fn assert_active_ui_camera(app: &mut App) {
            let mut cameras = app
                .world_mut()
                .query::<(Entity, &Camera, Has<bevy::ui::IsDefaultUiCamera>)>();
            let mut active = None;
            for (entity, camera, ui_default) in cameras.iter(app.world()) {
                assert_eq!(camera.is_active, ui_default);
                if camera.is_active {
                    assert!(active.replace(entity).is_none(), "multiple active cameras");
                }
            }
            let mut ui_camera =
                bevy::ecs::system::SystemState::<bevy::ui::DefaultUiCamera>::new(app.world_mut());
            assert_eq!(ui_camera.get(app.world()).get(), active);
            assert!(active.is_some());
        }

        let mut app = app();
        assert_active_ui_camera(&mut app);
        let mut ships = app.world_mut().query_filtered::<Entity, With<PilotShip>>();
        let ship = ships.single(app.world()).unwrap();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        assert!(!app.world().resource::<WalkingState>().active);
        assert!(app.world().resource::<FlightInputState>().is_enabled());
        assert_eq!(ships.single(app.world()).unwrap(), ship);
        assert_active_ui_camera(&mut app);
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::KeyR);
            keys.clear();
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        assert!(app.world().resource::<WalkingState>().active);
        assert_eq!(ships.single(app.world()).unwrap(), ship);
        assert_active_ui_camera(&mut app);
    }

    #[test]
    fn pushing_into_a_terrace_keeps_ground_velocity_zero_and_full_jump_height() {
        let (terrain, start, heading) = PlanetContact::test_terrace();
        let mut app = app_with_terrain(terrain);
        place_walker(
            app.world_mut(),
            start,
            Some(Transform::IDENTITY.looking_to(heading, start).rotation),
        );
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let body = app.world().resource::<WalkingState>().body;
        let initial = app.world().get::<Position>(body).unwrap().0;
        for _ in 0..120 {
            app.update();
        }
        let position = app.world().get::<Position>(body).unwrap().0;
        let velocity = app.world().get::<LinearVelocity>(body).unwrap().0;
        assert!(app.world().get::<GroundState>(body).unwrap().grounded);
        // The move into the face is refused, and the part along it kept
        // (slice 2b): the walker slides along the terrace, never into it.
        assert!(
            (position - initial).dot(heading) < 0.7,
            "walked through terrace: {position:?}"
        );
        assert!(
            velocity.dot(position.normalize()).abs() < 0.02,
            "gravity accumulated while blocked: {velocity:?}"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear_just_pressed(KeyCode::Space);
        let mut peak = position.length();
        for _ in 0..110 {
            app.update();
            peak = peak.max(app.world().get::<Position>(body).unwrap().0.length());
        }
        assert!(
            peak - position.length() > 2.7,
            "wall reduced jump rise to {}",
            peak - position.length()
        );
    }

    #[test]
    fn landing_beside_a_terrace_clears_footprint_and_allows_walking_away() {
        let (terrain, start, heading) = PlanetContact::test_terrace();
        let near_edge = (start * terrain.sample(start).radius + heading * 0.5).normalize();
        let mut app = app_with_terrain(terrain);
        place_walker(
            app.world_mut(),
            near_edge,
            Some(Transform::IDENTITY.looking_to(-heading, near_edge).rotation),
        );
        let body = app.world().resource::<WalkingState>().body;
        let before = app.world().get::<Position>(body).unwrap().0;
        let support = footprint(app.world().resource::<PlanetContact>(), before.as_dvec3()).support;
        assert!(before.length() - HALF_HEIGHT >= support);
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        for _ in 0..15 {
            app.update();
        }
        let after = app.world().get::<Position>(body).unwrap().0;
        assert!(
            (after - before).dot(-heading) > 1.0,
            "ledge trapped separating motion"
        );
    }

    /// Walk into a one-layer rise for a second, with auto step on
    /// or off and with or without a jump at the start: how far above the
    /// lower cap the feet end, and whether they are on the ground.
    fn walk_into_a_layer(auto_step: bool, jump: bool) -> (f32, bool) {
        let (terrain, start, heading) = PlanetContact::test_rise(0.9..=1.0);
        let lower = terrain.sample(start).radius;
        let mut app = app_with_terrain(terrain);
        app.world_mut().resource_mut::<WalkingConfig>().auto_step = auto_step;
        place_walker(
            app.world_mut(),
            start,
            Some(Transform::IDENTITY.looking_to(heading, start).rotation),
        );
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyW);
        if jump {
            keys.press(KeyCode::Space);
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Space);
        // A second of walking into it, then time to land: a full jump is
        // about two and a half seconds in the air.
        for _ in 0..60 {
            app.update();
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);
        let body = app.world().resource::<WalkingState>().body;
        for _ in 0..900 {
            if app.world().get::<GroundState>(body).unwrap().grounded {
                break;
            }
            app.update();
        }
        let feet = app.world().get::<Position>(body).unwrap().0.length() - HALF_HEIGHT;
        let grounded = app.world().get::<GroundState>(body).unwrap().grounded;
        (feet - CONTACT_SKIN - lower, grounded)
    }

    /// `player-settings` design 5: on (the default, today's walker) a layer
    /// is walked up without a key.
    #[test]
    fn with_auto_step_on_a_walker_walks_up_a_layer() {
        assert!(WalkingConfig::default().auto_step, "on by default");
        let (up, grounded) = walk_into_a_layer(true, false);
        assert!(
            grounded && (0.85..1.2).contains(&up),
            "feet {up} m over the lower cap"
        );
    }

    /// Off, the same layer stops it, and a jump takes it up.
    #[test]
    fn with_auto_step_off_a_layer_stops_the_walker_until_it_jumps() {
        let (up, grounded) = walk_into_a_layer(false, false);
        assert!(grounded && up.abs() < 0.1, "feet {up} m over the lower cap");
        let (up, grounded) = walk_into_a_layer(false, true);
        assert!(
            grounded && (0.85..1.2).contains(&up),
            "jumped to {up} m over the lower cap"
        );
    }

    /// Off, a flight of stairs still walks: its risers are under
    /// [`MANUAL_STEP_M`].
    #[test]
    fn with_auto_step_off_a_walker_still_climbs_a_flight() {
        use pbd_core::settlement::pieces::Surface;
        let (terrain, flat, house) = village_house("Half-timbered house");
        let Some(&Surface::Flight { foot, dir, .. }) = house
            .surfaces
            .iter()
            .find(|s| matches!(s, Surface::Flight { .. }))
        else {
            panic!("a flight");
        };
        let side = Vec2::new(-dir.y, dir.x);
        let mut app = app_with_terrain_at(terrain, flat);
        app.world_mut().resource_mut::<WalkingConfig>().auto_step = false;
        app.insert_resource(Structures(vec![house.clone()]));
        let start = foot - dir * 1.0;
        stand_in(&mut app, &house, start.x, 0.0, start.y);
        let up = walk_house(
            &mut app,
            &house,
            move |p| (dir - side * ((p - foot).dot(side) * 2.0)).normalize(),
            |l| l.y >= 3.0 - 0.05,
            300,
        );
        assert!(up.end.y >= 2.95, "reached {} m", up.end.y);
        assert_eq!(up.airborne, 0, "ticks in the air going up");
    }

    /// A pool beside a bank on the real column tier (`swimming` 4): round a
    /// finest cell `W` on generated land, every column within 25 m is made
    /// either water `depth` layers deep, its surface at `W`'s old ground, or a
    /// bank `rise` layers over that surface. The bank is the row of cells
    /// past `W`'s neighbours `B1` and `B2`, so its edge is the hex zig-zag
    /// whose faces meet the row at 30 degrees.
    struct Pool {
        terrain: PlanetContact,
        /// `W`'s direction.
        w: Vec3,
        /// Into the face `W | B1`.
        heading: Vec3,
        /// Along the bank's row.
        along: Vec3,
        /// The unit normal into the bank.
        into: Vec3,
        /// The water's surface, a radius.
        surface: f32,
    }

    /// Water `depth` layers deep round `W` and a bank `rise` layers over its
    /// surface past it; with `on_circle` the pool sits on the great circle
    /// z = 0, where `any_orthonormal_vector` flips (`wall-snap`), with the
    /// bank's row crossing that circle as steeply as the hex allows.
    fn pool_and_bank_at(depth: usize, rise: usize, on_circle: bool) -> Pool {
        pool_rows(&[-(depth as isize), rise as isize], on_circle)
    }

    /// A pool whose bed or bank in each row of cells parallel to the bank is
    /// `rows[k]` layers over the water's surface (negative: under it), the
    /// row through `W` first and the last row going on: the owner's
    /// staircase (`swimming` 5) is `[-2, -1, 0]`.
    fn pool_rows(rows: &[isize], on_circle: bool) -> Pool {
        pool_rows_under(rows, &[], on_circle)
    }

    /// [`pool_rows`] with each row's own water: row `k`'s water stands
    /// `waters[k]` layers over the pool's surface (nought where `waters` is
    /// short), so a higher reach can stand beside the pool, as the reach
    /// above a fall does over its foot (`swimming` 6). [`Pool::surface`]
    /// stays the surface of the water in the row through `W`, which must be
    /// nought.
    fn pool_rows_under(rows: &[isize], waters: &[isize], on_circle: bool) -> Pool {
        use pbd_core::{column::layer_altitude, terrain::Material};
        assert_eq!(waters.first().copied().unwrap_or(0), 0, "W's water");
        let fibonacci = (0..4096).map(|index| {
            let y = 1.0 - 2.0 * (index as f32 + 0.5) / 4096.0;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let a = std::f32::consts::PI * (3.0 - 5_f32.sqrt()) * index as f32;
            Vec3::new(r * a.cos(), y, r * a.sin())
        });
        let land = |d: &Vec3| crate::planet::surface_height(*d) > 10.0;
        let inland = if on_circle {
            fibonacci
                .map(|d| Vec3::new(d.x, d.y, 0.0).normalize())
                .find(land)
        } else {
            fibonacci.filter(|d| d.z.abs() > 0.3).find(land)
        }
        .expect("land on the test planet");
        let mut set = crate::planet::lod::generate_fine(
            inland,
            &crate::config::ColumnSettings::default(),
            &pbd_core::edits::Edits::new(),
        );
        let records = set.finest_records().to_vec();
        let centre = |i: usize| Vec3::from_slice(&records[i].direction_height[..3]);
        let w = (0..records.len())
            .max_by(|&a, &b| centre(a).dot(inland).total_cmp(&centre(b).dot(inland)))
            .unwrap();
        let wc = centre(w);
        let tangent = |v: Vec3| (v - wc * v.dot(wc)).normalize();
        let degree = records[w].degree();
        let pair = |k: usize| {
            (
                set.finest_neighbors[w][k] as usize,
                set.finest_neighbors[w][(k + 1) % degree] as usize,
            )
        };
        let side = |(b1, b2): (usize, usize)| tangent((centre(b1) + centre(b2)) * 0.5 - wc);
        // Off the circle the first side, as it always was; on it, the side
        // whose row runs most nearly across the circle.
        let k = if on_circle {
            (0..degree)
                .max_by(|&a, &b| {
                    let z = |k| wc.cross(side(pair(k))).z.abs();
                    z(a).total_cmp(&z(b))
                })
                .unwrap()
        } else {
            0
        };
        let (b1, b2) = pair(k);
        let into = side((b1, b2));
        let heading = tangent(centre(b1) - wc);
        let along = wc.cross(into).normalize();
        let g = set.columns.column(w).and_then(|c| c.surface()).unwrap();
        let surface = layer_altitude(g) + 1.0;
        assert!(
            surface > crate::planet::terrain_config().sea_level_m + 2.0,
            "a pool above the sea, not the sea: {surface}"
        );
        // The distance between rows of cells along the bank's normal.
        let pitch = ((centre(b1) + centre(b2)) * 0.5 - wc).length() * planet_radius();
        let near: Vec<usize> = (0..records.len())
            .filter(|&i| wc.angle_between(centre(i)) * planet_radius() < 25.0)
            .collect();
        for i in near {
            let s = (centre(i) - wc).dot(into) * planet_radius();
            let row = ((s / pitch).round().max(0.0) as usize).min(rows.len() - 1);
            let top = (g as isize + rows[row]) as usize;
            let water = (g as isize + waters.get(row).copied().unwrap_or(0)) as usize;
            let column = set.columns.column_mut(i).expect("a column");
            for layer in 1..pbd_core::column::LAYERS {
                let material = if layer <= top {
                    Material::Stone
                } else if layer <= water {
                    Material::Water
                } else {
                    Material::Air
                };
                column.set(layer, material);
            }
        }
        let mut terrain = PlanetContact::test_planet(5);
        terrain.set_fine(&std::sync::Arc::new(set));
        Pool {
            terrain,
            w: wc,
            heading,
            along,
            into,
            surface: planet_radius() + surface,
        }
    }

    /// What a run in the pool did: the feet over the surface at the end,
    /// whether grounded, how far into the bank (metres along its normal from
    /// `W`), the ticks a climb ran, and the longest step between ticks.
    struct Swim {
        feet_over_surface: f32,
        grounded: bool,
        into_bank: f32,
        climb_ticks: u32,
        longest_step: f32,
        /// The lowest the feet went, metres over the surface.
        lowest_feet: f32,
    }

    /// How a run in the pool starts: feet `under` metres under the surface
    /// (on the bed when `on_bed`), `offset` metres from `W` toward the bank,
    /// heading into the face or along the bank, auto step on or off.
    #[derive(Clone, Copy)]
    struct Start {
        under: f32,
        on_bed: bool,
        offset: f32,
        along_bank: bool,
        auto_step: bool,
    }

    const SWIMMING: Start = Start {
        under: 1.0,
        on_bed: false,
        offset: 0.0,
        along_bank: false,
        auto_step: true,
    };

    /// Put a walker in the pool and hold forward for two seconds.
    fn swim_into_bank(depth: usize, rise: usize, start: Start) -> Swim {
        swim_into_rows(&[-(depth as isize), rise as isize], start, 128)
    }

    /// [`swim_into_bank`] in a [`pool_rows`] pool, holding forward `ticks`.
    fn swim_into_rows(rows: &[isize], start: Start, ticks: u32) -> Swim {
        let pool = pool_rows(rows, false);
        let (wc, into, surface) = (pool.w, pool.into, pool.surface);
        let heading = if start.along_bank {
            pool.along
        } else {
            pool.heading
        };
        let mut app = app_with_terrain_at(pool.terrain, wc);
        app.world_mut().resource_mut::<WalkingConfig>().auto_step = start.auto_step;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 64.0,
        )));
        let at = (wc * surface + into * start.offset).normalize();
        let walker = place_at(
            &mut app,
            at * (surface - start.under + HALF_HEIGHT),
            start.on_bed,
        );
        {
            let mut state = app.world_mut().resource_mut::<WalkingState>();
            state.up = at;
            state.heading = tangent_heading(heading, at);
            state.pitch = 0.0;
            state.captured = true;
            state.scripted = true;
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let mut climb_ticks = 0;
        let mut longest_step = 0.0_f32;
        let mut last = app.world().get::<Position>(walker).unwrap().0;
        let mut lowest_feet = f32::MAX;
        for _ in 0..ticks {
            app.update();
            if app.world().resource::<WalkingState>().climb.is_some() {
                climb_ticks += 1;
            }
            let now = app.world().get::<Position>(walker).unwrap().0;
            longest_step = longest_step.max(now.distance(last));
            lowest_feet = lowest_feet.min(now.length() - HALF_HEIGHT - surface);
            last = now;
        }
        let ground = app.world().get::<GroundState>(walker).unwrap();
        Swim {
            feet_over_surface: last.length() - HALF_HEIGHT - surface,
            grounded: ground.grounded,
            into_bank: (last.normalize() - wc).dot(into) * planet_radius(),
            climb_ticks,
            longest_step,
            lowest_feet,
        }
    }

    /// `swimming` 4: a swimmer at the surface pressing into a bank one or two
    /// layers over the water climbs onto it, in about 0.4 s and no jump.
    #[test]
    fn a_swimmer_climbs_out_onto_a_one_or_two_layer_bank() {
        for rise in [1, 2] {
            let swim = swim_into_bank(4, rise, SWIMMING);
            assert!(
                swim.grounded && (swim.feet_over_surface - rise as f32).abs() < 0.1,
                "a {rise}-layer bank: feet {:.2} m over the surface, grounded {}",
                swim.feet_over_surface,
                swim.grounded
            );
            assert!(swim.into_bank > 1.5, "on the bank: {:.2} m", swim.into_bank);
            // 0.4 s at 64 Hz is 26 ticks; the step is eased, never a jump.
            assert!(
                (19..=32).contains(&swim.climb_ticks),
                "the climb ran {} ticks",
                swim.climb_ticks
            );
            assert!(
                swim.longest_step < 0.35,
                "a step of {:.2} m in one tick",
                swim.longest_step
            );
        }
    }

    /// Three layers over the water is not climbed: the swimmer stays in.
    #[test]
    fn a_swimmer_does_not_climb_a_three_layer_bank() {
        let swim = swim_into_bank(4, 3, SWIMMING);
        assert_eq!(swim.climb_ticks, 0);
        assert!(
            swim.feet_over_surface < 0.0 && swim.into_bank < 1.5,
            "still in the water: feet {:.2} m over the surface, {:.2} m in",
            swim.feet_over_surface,
            swim.into_bank
        );
    }

    /// `swimming` 6 (owner, 2026-11-16: "in river, I can't swim to the
    /// surface if I start at a lower block on a waterfall"): a walker on the
    /// bed holding the swim control brings its eyes over the surface, in a
    /// river's two layers and in a fall's four-layer pool under a higher
    /// reach. Before, any rise in water up to two layers deep was taken for
    /// a wading jump (land gravity, no drag), the thrust lost to gravity, and
    /// the eyes stayed 0.4 m under.
    #[test]
    fn a_walker_on_a_river_bed_swims_up_to_the_surface() {
        for (rows, waters) in [
            (&[-2isize, -2][..], &[0isize, 0][..]),
            (&[-4, 0][..], &[0, 2][..]),
        ] {
            let pool = pool_rows_under(rows, waters, false);
            let (wc, surface) = (pool.w, pool.surface);
            let mut app = app_with_terrain_at(pool.terrain, wc);
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 64.0,
            )));
            // Sunk to the bed, as a swimmer who dived is: eyes under, so
            // not grounded, and no jump to take.
            let bed = surface + rows[0] as f32;
            let walker = place_at(&mut app, wc * (bed + HALF_HEIGHT + 0.01), false);
            {
                let mut state = app.world_mut().resource_mut::<WalkingState>();
                state.up = wc;
                state.captured = true;
                state.scripted = true;
            }
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::Space);
            let mut highest = f32::MIN;
            for _ in 0..192 {
                app.update();
                let p = app.world().get::<Position>(walker).unwrap().0;
                highest = highest.max(p.length() - HALF_HEIGHT + EYE_HEIGHT - surface);
            }
            assert!(
                highest > 0.3,
                "{rows:?} under {waters:?}: the eyes rose to {highest:.2} m over the surface"
            );
        }
    }

    /// Swimming along a one-layer bank, brushing its faces, does not climb.
    #[test]
    fn a_swimmer_moving_along_the_bank_does_not_climb() {
        let swim = swim_into_bank(
            4,
            1,
            Start {
                offset: 1.2,
                along_bank: true,
                ..SWIMMING
            },
        );
        assert_eq!(swim.climb_ticks, 0, "climbed swimming along the bank");
        assert!(swim.feet_over_surface < 0.0);
    }

    /// A walker wading on the bed of a one-layer shallow climbs a bank two
    /// layers over its feet; so does one in a two-layer shallow whose bank's
    /// top is level with the surface.
    #[test]
    fn a_wading_walker_climbs_a_two_layer_bank() {
        for (depth, rise) in [(1, 1), (2, 0)] {
            let swim = swim_into_bank(
                depth,
                rise,
                Start {
                    under: depth as f32 - CONTACT_SKIN,
                    on_bed: true,
                    ..SWIMMING
                },
            );
            assert!(
                swim.climb_ticks > 0
                    && swim.grounded
                    && (swim.feet_over_surface - rise as f32).abs() < 0.1,
                "wading {depth} deep at a bank {rise} over the surface: feet {:.2} m over it, {} climb ticks",
                swim.feet_over_surface,
                swim.climb_ticks
            );
        }
    }

    /// `swimming` 5, the owner: "Often times I'm swimming in 2 depth water
    /// and my feet hits the floor when swimming to depth 1." A swimmer in
    /// mid-water over a two-layer pool, its feet under the top of a shelf
    /// one layer under the surface and off the bed, holding forward into the
    /// shelf, steps up onto it before it has sunk to the bed (where a wader's
    /// rule would take it), and carries on over it.
    #[test]
    fn a_swimmer_steps_from_two_layer_water_onto_a_one_layer_shelf() {
        for (under, offset) in [(1.3, 0.5), (1.5, 0.5), (1.5, 0.3)] {
            let swim = swim_into_rows(
                &[-2, -1],
                Start {
                    under,
                    offset,
                    ..SWIMMING
                },
                128,
            );
            let what = format!("{under} m under, {offset} m toward the shelf");
            assert!(swim.climb_ticks > 0, "{what}: no step up");
            assert!(
                swim.lowest_feet > -1.9,
                "{what}: sank to the bed first, feet {:.2} m under the surface",
                -swim.lowest_feet
            );
            assert!(
                swim.into_bank > 4.0 && swim.feet_over_surface > -1.1,
                "{what}: {:.2} m on, feet {:.2} m over the surface",
                swim.into_bank,
                swim.feet_over_surface
            );
            assert!(
                swim.longest_step < 0.35,
                "{what}: a step of {:.2} m in one tick",
                swim.longest_step
            );
        }
    }

    /// The owner's sketch: water two deep, a shelf one deep, then the bank
    /// level with the surface. Holding forward ends standing on the bank.
    #[test]
    fn a_swimmer_climbs_the_owners_staircase_onto_the_bank() {
        for (under, offset) in [(1.0, 0.0), (1.5, 0.5)] {
            let swim = swim_into_rows(
                &[-2, -1, 0],
                Start {
                    under,
                    offset,
                    ..SWIMMING
                },
                256,
            );
            assert!(
                swim.grounded && swim.feet_over_surface.abs() < 0.1 && swim.into_bank > 4.5,
                "{under} m under: {:.2} m on, feet {:.2} m over the surface, grounded {}",
                swim.into_bank,
                swim.feet_over_surface,
                swim.grounded
            );
        }
    }

    /// Swimming along a submerged step, brushing it, does not climb it.
    #[test]
    fn a_swimmer_moving_along_a_submerged_step_does_not_climb() {
        let swim = swim_into_rows(
            &[-2, -1],
            Start {
                under: 1.5,
                offset: 0.6,
                along_bank: true,
                ..SWIMMING
            },
            128,
        );
        assert_eq!(swim.climb_ticks, 0, "climbed swimming along the step");
    }

    /// With auto step off the climb is off too, and the bank stops the swimmer.
    #[test]
    fn with_auto_step_off_a_swimmer_does_not_auto_climb() {
        let swim = swim_into_bank(
            4,
            1,
            Start {
                auto_step: false,
                ..SWIMMING
            },
        );
        assert_eq!(swim.climb_ticks, 0);
        assert!(swim.feet_over_surface < 0.0, "still in the water");
    }

    /// What a run beside a wall did (`wall-snap`).
    struct Brush {
        /// The most the feet rose in one tick, metres.
        highest_tick_rise: f32,
        /// The highest the feet came over the floor (or the water's surface
        /// for a swimmer), metres.
        highest_feet: f32,
        /// How many times the walker crossed z = 0.
        crossings: u32,
        /// How far it ended along the bank from where it started, metres.
        along: f32,
    }

    /// Walk or swim beside a wall `rise` layers tall, for `ticks` at 64 Hz,
    /// holding forward. The walker starts `offset` metres toward the bank
    /// from `W` and `back` metres back along the bank (from where its row
    /// crosses z = 0, `on_circle`), heading along the bank and turned `lean`
    /// radians into it, turning right (into the bank) at `turn` radians a
    /// second. With `depth` zero it walks on dry ground; with `depth` it swims
    /// `under` metres under the surface.
    #[allow(clippy::too_many_arguments)]
    fn brush_wall(
        on_circle: bool,
        depth: usize,
        rise: usize,
        under: f32,
        offset: f32,
        back: f32,
        lean: f32,
        turn: f32,
        ticks: u32,
    ) -> Brush {
        let pool = pool_and_bank_at(depth, rise, on_circle);
        let (wc, into, along, surface) = (pool.w, pool.into, pool.along, pool.surface);
        let line = wc * surface + into * offset;
        // Where the line along the bank crosses z = 0, on the circle.
        let t0 = if on_circle {
            assert!(
                along.z.abs() > 0.5,
                "the bank runs across the circle: {along}"
            );
            -line.z / along.z
        } else {
            0.0
        };
        assert!(t0.abs() < 12.0, "z = 0 is {t0} m along the bank");
        let dry = depth == 0;
        let mut app = app_with_terrain_at(pool.terrain, wc);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 64.0,
        )));
        app.world_mut().resource_mut::<WalkingConfig>().turn = turn;
        let at = (line + along * (t0 - back)).normalize();
        // On the circle exactly, where the sign of z is the rounding's.
        let at = if on_circle && back == 0.0 {
            Vec3::new(at.x, at.y, 0.0).normalize()
        } else {
            at
        };
        let walker = place_at(
            &mut app,
            if dry {
                at * (surface + CONTACT_SKIN + HALF_HEIGHT)
            } else {
                at * (surface - under + HALF_HEIGHT)
            },
            dry,
        );
        let heading = along * lean.cos() + into * lean.sin();
        {
            let mut state = app.world_mut().resource_mut::<WalkingState>();
            state.up = at;
            state.heading = tangent_heading(heading, at);
            state.pitch = 0.0;
            state.captured = true;
            state.scripted = true;
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let start = app.world().get::<Position>(walker).unwrap().0;
        let clear = footprint(app.world().resource::<PlanetContact>(), start.as_dvec3()).support;
        assert!(
            start.length() - HALF_HEIGHT - clear > -0.05,
            "the walker starts clear of the wall"
        );
        let mut last = start;
        let mut brush = Brush {
            highest_tick_rise: 0.0,
            highest_feet: f32::MIN,
            crossings: 0,
            along: 0.0,
        };
        for _ in 0..ticks {
            app.update();
            let now = app.world().get::<Position>(walker).unwrap().0;
            brush.highest_tick_rise = brush.highest_tick_rise.max(now.length() - last.length());
            brush.highest_feet = brush.highest_feet.max(now.length() - HALF_HEIGHT - surface);
            if now.z.signum() != last.z.signum() {
                brush.crossings += 1;
            }
            last = now;
        }
        brush.along = (last.normalize() - start.normalize()).dot(along) * planet_radius();
        brush
    }

    /// `wall-snap`: a body pressed into a wall rests with a footprint point
    /// within a millimetre of the wall's edge, and the refused move's radial
    /// step (a swimmer sinking, a walker held at its floor) re-rounds its
    /// direction and every so often puts that point inside the wall. The
    /// refusal read the wall's top as the floor and stood the body on it in
    /// one tick: a swimmer 4.4 to 7 m, a walker 3 m, in 40 of these 240
    /// runs before the fix. Two seconds pressed into a three-layer wall at
    /// spots 14 cm apart along it, on the circle z = 0 the swimming write-up
    /// suspected and off it, walking and swimming: never lifted.
    #[test]
    fn a_body_pressed_against_a_tall_wall_is_never_stood_on_its_top() {
        use std::f32::consts::FRAC_PI_2;
        let mut lifted = Vec::new();
        let mut runs = 0;
        for (on_circle, depth, under) in [
            (false, 4, 1.0),
            (false, 4, 0.2),
            (true, 4, 1.0),
            (false, 0, 0.0),
        ] {
            for k in 0..20 {
                let back = (k as f32 - 9.5) * 0.14;
                for lean in [FRAC_PI_2, 1.2, 1.9] {
                    let brush = brush_wall(on_circle, depth, 3, under, 0.3, back, lean, 0.0, 128);
                    runs += 1;
                    // A walker on dry ground may step a layer; nothing rises
                    // more than that in a tick, and nothing stands on the wall.
                    if brush.highest_tick_rise > 1.05 || brush.highest_feet > 0.5 {
                        lifted.push(format!(
                            "z = 0 {on_circle}, depth {depth}, {under} m under, {back:.2} m along, leaning {lean:.2}: rose {:.2} m in a tick, feet {:.2} m up",
                            brush.highest_tick_rise, brush.highest_feet
                        ));
                    }
                }
            }
        }
        assert!(
            lifted.is_empty(),
            "stood on the wall in {} of {runs} runs:\n{}",
            lifted.len(),
            lifted.join("\n")
        );
    }

    /// `wall-snap`, the swimming write-up's second finding: a walker or a
    /// swimmer heading along a bank and leaning into it slid along the hex
    /// zig-zag only to its first inner corner and stopped dead there. It
    /// carries on now, at least half as far as the same walk with no bank.
    #[test]
    fn a_walker_leaning_into_a_hex_bank_slides_along_its_zig_zag() {
        for (depth, under) in [(0, 0.0), (4, 1.0)] {
            // The same walk out in the open, far from the bank.
            let free = brush_wall(false, depth, 3, under, -6.0, 2.0, 0.0, 0.0, 64).along;
            for lean in [0.3_f32, 0.6] {
                let brush = brush_wall(false, depth, 3, under, 0.3, 2.0, lean, 0.0, 64);
                let open = free * lean.cos();
                assert!(
                    brush.along > 0.5 * open,
                    "depth {depth}, leaning {lean}: {:.2} m along the bank, {:.2} m in the open",
                    brush.along,
                    open
                );
                assert!(brush.highest_feet < 0.5, "never on the bank");
            }
        }
    }

    /// `wall-snap`: walking round and round in a circle that crosses z = 0
    /// and runs into the wall every lap never stands the walker on the wall.
    #[test]
    fn walking_a_full_circle_round_z_0_beside_a_wall_never_snaps_up() {
        let step = WalkingConfig::default().step_height;
        for (depth, under, turn) in [(0, 0.0, 3.0), (4, 1.0, 1.5)] {
            let brush = brush_wall(true, depth, 3, under, 0.3, 0.5, 0.0, turn, 640);
            let what = format!("depth {depth}, turning {turn}");
            assert!(
                brush.crossings >= 2,
                "{what}: crossed z = 0 {} times",
                brush.crossings
            );
            assert!(
                brush.highest_tick_rise < step + 0.05,
                "{what}: lifted {:.2} m in one tick",
                brush.highest_tick_rise
            );
            assert!(
                brush.highest_feet < 0.5,
                "{what}: feet {:.2} m over the floor or surface",
                brush.highest_feet
            );
        }
    }

    /// `taller-mountains` decision 8, survey H4: a new version-6 world starts
    /// on a level plain near the spawn direction, and a version 4 or 5 world
    /// never played starts where it always did, on the nearest dry land.
    #[test]
    fn a_new_world_starts_on_level_ground_and_old_versions_keep_their_start() {
        let ground = PlanetContact::test_planet(5);
        let sea = crate::sea::Sea::new(&crate::config::WaterSettings::default()).radius;
        let spawn = FlightViewConfig::default().spawn_direction;
        let land = ground.find_land_near(spawn).normalize();
        for version in [4, 5] {
            assert_eq!(start_for_version(version, &ground, sea, spawn), land);
        }
        let start = start_for_version(6, &ground, sea, spawn);
        assert!(
            crate::vehicles::place::level_plain(sea, start),
            "the start is a level plain with level spots round it"
        );
        assert!(
            !crate::vehicles::place::level_plain(sea, land),
            "on version 6 the old start is not level, so this test tells the rules apart"
        );
    }

    /// A building of Holbrook's village, cut on the finest cells at the flat
    /// test land, its ground floor on that land (slice 2b).
    fn village_house(
        name: &str,
    ) -> (
        PlanetContact,
        Vec3,
        pbd_core::settlement::pieces::BuildingSolids,
    ) {
        use pbd_core::settlement::chart::chart;
        use pbd_core::settlement::neighbour;
        use pbd_core::settlement::pieces::{Meshes, cut_building};
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let template = crate::towns::load_template("village");
        let kits = crate::towns::load_kits();
        let def = template
            .buildings
            .iter()
            .find(|b| b.name == name)
            .expect(name)
            .clone();
        // 25 m off the test land's cell centre, which is one of the sphere's
        // twelve pentagons (no layout is charted across one), and on the same
        // flat cell.
        let site = (flat + flat.any_orthonormal_vector() * (25.0 / planet_radius())).normalize();
        let patch = crate::towns::patch_round(site, planet_radius(), 40.0);
        let at = patch.nearest(site).unwrap();
        let (_, east) = pbd_core::geo::north_east(patch.cells[at].direction);
        let d0 = patch.side_toward(at, east);
        let mut wanted = std::collections::BTreeSet::new();
        for &[c, r] in &def.cells {
            wanted.insert((c, r));
            for d in 0..6 {
                wanted.insert(neighbour(c, r, d));
            }
        }
        let chart = chart(&patch, (def.cells[0][0], def.cells[0][1]), at, d0, &wanted).unwrap();
        let floor = terrain.sample(site).floor_radius;
        let mut meshes = Meshes::new();
        let house = cut_building(
            &mut meshes,
            &|_: &str| 2.0,
            &patch,
            &chart,
            &def,
            kits.get(&def.kit).unwrap(),
            planet_radius(),
            floor - planet_radius(),
        )
        .unwrap();
        (terrain, flat, house)
    }

    /// Put the walker's body at a point of a house's frame, `feet` over its
    /// ground floor, standing.
    fn stand_in(
        app: &mut App,
        house: &pbd_core::settlement::pieces::BuildingSolids,
        x: f32,
        feet: f32,
        z: f32,
    ) {
        let p = house
            .frame
            .world(Vec3::new(x, feet + HALF_HEIGHT + CONTACT_SKIN, z));
        place_walker(app.world_mut(), p.normalize(), None);
        let body = app.world().resource::<WalkingState>().body;
        app.world_mut().get_mut::<Position>(body).unwrap().0 = p;
        let mut ground = app.world_mut().get_mut::<GroundState>(body).unwrap();
        ground.previous = p;
        ground.grounded = true;
    }

    /// What a scripted walk did: ticks whose eye moved more than 0.12 m (the
    /// pitch line at the walk line climbs 0.088 m a tick at 8 m/s, and a
    /// tread would jump 0.2 m), ticks in the air, and where it ended.
    struct Walk {
        jumps: u32,
        /// The most the eye rose in a tick, metres.
        most_rise: f32,
        airborne: u32,
        ticks: u32,
        end: Vec3,
    }

    /// Hold W, steering each tick along `steer` of the body's place in the
    /// house's plan, until `done` of its place in the frame (feet height in
    /// `y`) or `max` ticks.
    fn walk_house(
        app: &mut App,
        house: &pbd_core::settlement::pieces::BuildingSolids,
        steer: impl Fn(Vec2) -> Vec2,
        mut done: impl FnMut(Vec3) -> bool,
        max: u32,
    ) -> Walk {
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let body = app.world().resource::<WalkingState>().body;
        let f = house.frame;
        let mut walk = Walk {
            jumps: 0,
            most_rise: 0.0,
            airborne: 0,
            ticks: 0,
            end: Vec3::ZERO,
        };
        let mut eye = None::<f32>;
        for _ in 0..max {
            let p = app.world().get::<Position>(body).unwrap().0;
            let mut local = f.local(p);
            local.y -= HALF_HEIGHT;
            walk.end = local;
            if done(local) {
                break;
            }
            let d = steer(Vec2::new(local.x, local.z));
            let dir = f.x * d.x + f.z * d.y;
            app.world_mut()
                .resource_mut::<WalkingState>()
                .face(p.normalize(), dir);
            app.update();
            walk.ticks += 1;
            let p = app.world().get::<Position>(body).unwrap().0;
            let e = p.length();
            if eye.is_some_and(|last| (e - last).abs() > 0.12) {
                walk.jumps += 1;
            }
            if let Some(last) = eye {
                walk.most_rise = walk.most_rise.max(e - last);
            }
            eye = Some(e);
            if !app.world().get::<GroundState>(body).unwrap().grounded {
                walk.airborne += 1;
            }
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);
        walk
    }

    /// `world/roads`, "A road slopes, never steps" (`townsfolk` task 8.2): a
    /// road of road pieces climbing ten layers, a layer a cell, walked up
    /// at the walking speed along its line, and down again: the feet rise
    /// the ten layers, the eye never jumps, and never a tick in the air.
    #[test]
    fn a_walker_climbs_a_road_over_ten_layers_without_a_step() {
        use pbd_core::roads::{self, Kind, RoadCell, Surface};
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        // Off the test land's pentagon centre, on the same flat cell.
        let start = (flat + flat.any_orthonormal_vector() * (25.0 / planet_radius())).normalize();
        let east = Vec3::Y.cross(start).normalize();
        let mut keys = vec![roads::nearest_key(start).unwrap()];
        while keys.len() < 13 {
            let last = *keys.last().unwrap();
            let c = roads::centre(last).unwrap();
            let next = roads::neighbours(last)
                .into_iter()
                .max_by(|a, b| {
                    let along = |k: u32| (roads::centre(k).unwrap() - c).normalize().dot(east);
                    along(*a).total_cmp(&along(*b))
                })
                .unwrap();
            keys.push(next);
        }
        // Flat for a cell, ten layers a layer a cell, flat for two: floors
        // standing over the test land's ground, three layers clear of it.
        let mut app = app_with_terrain_at(terrain, flat);
        let ground_m = {
            let body = app.world().resource::<WalkingState>().body;
            let local = app.world().get::<Position>(body).unwrap().0;
            let o = crate::sim_origin::origin_of(app.world());
            o.query_point(local).length() - planet_radius() - HALF_HEIGHT
        };
        let base = ground_m.ceil() as i32 + 3;
        let height = |k: usize| base + k.saturating_sub(1).min(10) as i32;
        let cells: Vec<RoadCell> = (0..keys.len())
            .map(|k| {
                let up =
                    (k + 1 < keys.len() && height(k + 1) == height(k) + 1).then(|| keys[k + 1]);
                RoadCell {
                    key: keys[k],
                    base_m: height(k),
                    kind: Kind::Ground,
                    raised: false,
                    cut_fill: 0,
                    bed: Default::default(),
                    up,
                    from: up.and(k.checked_sub(1).map(|j| keys[j])),
                }
            })
            .collect();
        let pieces: Vec<_> = cells
            .iter()
            .map(|c| roads::piece::cut(c, Surface::Gravel, &[], planet_radius(), &|_| 2.0).unwrap())
            .collect();
        let road = crate::roads::RoadPieces {
            speed: vec![1.15; pieces.len()],
            solids: pieces.into_iter().map(|p| p.solids).collect(),
        };
        let first = road.solids[0].clone();
        let road_frames: Vec<_> = road.solids.iter().map(|b| b.frame).collect();
        app.insert_resource(road);
        // Captured first, and a step taken: what capturing does to the
        // walker is done before it is stood on the road.
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.update();
        {
            // On the first cell's floor, placed through the origin.
            let p = first.frame.world(Vec3::new(
                0.0,
                roads::piece::LIFT_M + HALF_HEIGHT + CONTACT_SKIN,
                0.0,
            ));
            let local = crate::sim_origin::origin_of(app.world()).from_query_point(p);
            let body = app.world().resource::<WalkingState>().body;
            app.world_mut().get_mut::<Position>(body).unwrap().0 = local;
            let mut ground = app.world_mut().get_mut::<GroundState>(body).unwrap();
            ground.previous = local;
            ground.grounded = true;
        }
        // Walk toward a planet point, in the planet's frame through the
        // origin (the walk is long enough for the origin to move under it).
        // From cell centre to cell centre along the road, each in turn.
        let walk = |app: &mut App, stops: &[Vec3], done: &dyn Fn(f32) -> bool| -> Walk {
            let mut next = 0;
            app.world_mut().resource_mut::<WalkingState>().captured = true;
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyW);
            let body = app.world().resource::<WalkingState>().body;
            let mut w = Walk {
                jumps: 0,
                most_rise: 0.0,
                airborne: 0,
                ticks: 0,
                end: Vec3::ZERO,
            };
            let mut eye = None::<f32>;
            for _ in 0..900 {
                let o = crate::sim_origin::origin_of(app.world());
                let local = app.world().get::<Position>(body).unwrap().0;
                let p = o.query_point(local);
                let mut l = first.frame.local(p);
                // Feet over the road's foot, along the radius (the first cell's
                // frame is a tangent plane, 9 cm off the sphere 30 m out).
                l.y = p.length() - HALF_HEIGHT - planet_radius() - base as f32;
                w.end = l;
                if done(l.y) {
                    break;
                }
                let up = p.normalize();
                let flat = |q: Vec3| (q - p).reject_from(up);
                while next + 1 < stops.len() && flat(stops[next]).length() < 0.4 {
                    next += 1;
                }
                let dir = flat(stops[next]).normalize();
                app.world_mut().resource_mut::<WalkingState>().face(up, dir);
                app.update();
                w.ticks += 1;
                let o = crate::sim_origin::origin_of(app.world());
                let e = o
                    .query_point(app.world().get::<Position>(body).unwrap().0)
                    .length();
                if eye.is_some_and(|last| (e - last).abs() > 0.12) {
                    w.jumps += 1;
                }
                eye = Some(e);
                if !app.world().get::<GroundState>(body).unwrap().grounded {
                    w.airborne += 1;
                }
            }
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .release(KeyCode::KeyW);
            w
        };
        let stops: Vec<Vec3> = road_frames.iter().map(|f| f.origin).collect();
        let up = walk(&mut app, &stops, &|y| y >= 10.0);
        assert!(
            up.end.y >= 10.0 && up.end.y < 11.0,
            "climbed to {} m in {} ticks",
            up.end.y,
            up.ticks
        );
        // Ten cells of 2.4 to 3.1 m at 8 m/s, at sixty ticks a second.
        assert!(up.ticks > 150, "walked up in {} ticks", up.ticks);
        assert_eq!(up.jumps, 0, "eye jumps going up");
        assert_eq!(up.airborne, 0, "ticks in the air going up");
        let back: Vec<Vec3> = stops.iter().rev().copied().collect();
        let down = walk(&mut app, &back, &|y| y <= 0.1);
        assert!(
            down.end.y <= 0.1 && down.end.y > -0.5,
            "came down to {} m",
            down.end.y
        );
        assert_eq!(down.jumps, 0, "eye jumps coming down");
        assert_eq!(down.airborne, 0, "ticks in the air coming down");
    }

    /// Slice 2b, as `tenebris-towns` section 5 did in the mockup: up and
    /// down a Fieldstone house's newel at the walking speed, on the walk
    /// line, with no eye jump and never a tick in the air.
    #[test]
    fn a_walker_climbs_a_newel_and_comes_down_it_on_its_pitch_line() {
        use pbd_core::settlement::pieces::Surface;
        let (terrain, flat, house) = village_house("Fieldstone house");
        let Some(&Surface::Newel {
            centre,
            start,
            sense,
            top,
            ..
        }) = house
            .surfaces
            .iter()
            .find(|s| matches!(s, Surface::Newel { .. }))
        else {
            panic!("a newel");
        };
        let walk_r = 0.72;
        let on = |phi: f32| {
            let a = start + sense * phi;
            centre + Vec2::new(a.cos(), a.sin()) * walk_r
        };
        let steer = move |climb: f32| {
            move |p: Vec2| {
                let d = p - centre;
                let r = d.length().max(1e-3);
                let a = d.y.atan2(d.x);
                let along = Vec2::new(-a.sin(), a.cos()) * (sense * climb);
                (along + d / r * ((walk_r - r) * 3.0)).normalize()
            }
        };
        let mut app = app_with_terrain_at(terrain, flat);
        app.insert_resource(Structures(vec![house.clone()]));
        let foot = on(-0.3);
        stand_in(&mut app, &house, foot.x, 0.0, foot.y);
        let up = walk_house(&mut app, &house, steer(1.0), |l| l.y >= top - 0.05, 400);
        assert!(
            up.end.y >= top - 0.05,
            "reached {} of {top} m in {} ticks",
            up.end.y,
            up.ticks
        );
        assert_eq!(up.jumps, 0, "eye jumps going up");
        assert_eq!(up.airborne, 0, "ticks in the air going up");

        let mut app = app_with_terrain_at(PlanetContact::test_flat_land(5).0, flat);
        app.insert_resource(Structures(vec![house.clone()]));
        let landing = on(std::f32::consts::TAU * top / 3.0 + 0.3);
        stand_in(&mut app, &house, landing.x, top, landing.y);
        let down = walk_house(&mut app, &house, steer(-1.0), |l| l.y <= 0.05, 400);
        assert!(down.end.y <= 0.05, "came down to {} m", down.end.y);
        assert_eq!(down.jumps, 0, "eye jumps coming down");
        assert_eq!(down.airborne, 0, "ticks in the air coming down");
    }

    /// Up and down a half-timbered house's straight flight.
    #[test]
    fn a_walker_climbs_a_flight_and_comes_down_it_on_its_pitch_line() {
        use pbd_core::settlement::pieces::Surface;
        let (terrain, flat, house) = village_house("Half-timbered house");
        let Some(&Surface::Flight { foot, dir, len, .. }) = house
            .surfaces
            .iter()
            .find(|s| matches!(s, Surface::Flight { .. }))
        else {
            panic!("a flight");
        };
        let side = Vec2::new(-dir.y, dir.x);
        let steer = move |way: f32| {
            move |p: Vec2| (dir * way - side * ((p - foot).dot(side) * 2.0)).normalize()
        };
        let mut app = app_with_terrain_at(terrain, flat);
        app.insert_resource(Structures(vec![house.clone()]));
        let start = foot - dir * 1.0;
        stand_in(&mut app, &house, start.x, 0.0, start.y);
        let up = walk_house(&mut app, &house, steer(1.0), |l| l.y >= 3.0 - 0.05, 300);
        assert!(
            up.end.y >= 2.95,
            "reached {} m in {} ticks",
            up.end.y,
            up.ticks
        );
        assert_eq!(up.jumps, 0, "eye jumps going up");
        assert_eq!(up.airborne, 0, "ticks in the air going up");

        let mut app = app_with_terrain_at(PlanetContact::test_flat_land(5).0, flat);
        app.insert_resource(Structures(vec![house.clone()]));
        let top = foot + dir * (len - 0.3);
        stand_in(
            &mut app,
            &house,
            top.x,
            3.0 + pbd_core::settlement::pieces::LIFT_M,
            top.y,
        );
        let down = walk_house(&mut app, &house, steer(-1.0), |l| l.y <= 0.05, 300);
        assert!(down.end.y <= 0.05, "came down to {} m", down.end.y);
        assert_eq!(down.jumps, 0, "eye jumps coming down");
        assert_eq!(down.airborne, 0, "ticks in the air coming down");
    }

    /// `building-planner` design, "The scaffold's ladder bay": the walker
    /// walks up a scaffold's ladder from the ground onto its boards, 3 m up,
    /// with no jump and never a tick in the air, the ladder being among the
    /// walker's structures.
    #[test]
    fn a_walker_climbs_the_scaffolds_ladder_bay_onto_its_boards() {
        use pbd_core::building::scaffold::{BOARD_IN_M, BOARD_OUT_M, LADDER_RISE_M, ladder};
        use pbd_core::settlement::pieces::{BuildingSolids, Frame, Meshes, Solid};
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let up = flat.normalize();
        let heading = up.any_orthonormal_vector();
        let frame = Frame {
            origin: up * terrain.sample(up).floor_radius,
            x: heading,
            y: up,
            z: heading.cross(up),
        };
        // One bay's board walk, out along +x from a wall on x = 0.
        let board = Solid {
            outline: vec![
                Vec2::new(BOARD_IN_M, -0.8),
                Vec2::new(BOARD_OUT_M, -0.8),
                Vec2::new(BOARD_OUT_M, 0.8),
                Vec2::new(BOARD_IN_M, 0.8),
            ],
            y0: 2.94,
            y1: 3.0,
        };
        let mut meshes = Meshes::new();
        let mut surfaces = Vec::new();
        let foot = ladder(&mut meshes, &mut surfaces, &frame, Vec2::ZERO, Vec2::X, 3.0);
        let scaffold = BuildingSolids {
            frame,
            reach_m: 30.0,
            solids: vec![board],
            roof_plan: Vec::new(),
            surfaces,
            doors: Vec::new(),
            rooms: Default::default(),
            lights: Vec::new(),
            top_m: 0.0,
            furniture: Vec::new(),
        };
        let mut app = app_with_terrain_at(terrain, flat);
        app.insert_resource(Structures(vec![scaffold.clone()]));
        stand_in(&mut app, &scaffold, foot.x + 1.0, 0.0, foot.y);
        let up = walk_house(
            &mut app,
            &scaffold,
            |p| Vec2::new(-1.0, -p.y * 2.0).normalize(),
            |l| l.y >= 3.0 - 0.05 && l.x < BOARD_OUT_M,
            400,
        );
        assert!(
            up.end.y >= 2.95 && up.end.x < BOARD_OUT_M,
            "reached {} in {} ticks",
            up.end,
            up.ticks
        );
        // A ladder is steeper than a stair, so the eye climbs faster than the
        // stair tests' 0.12 m a tick; it still never snaps a tread at once.
        assert!(
            up.most_rise < LADDER_RISE_M,
            "the eye rose {} m in a tick",
            up.most_rise
        );
        assert_eq!(up.airborne, 0, "ticks in the air going up");
    }

    /// An upright ladder 4 m up a wall in `frame`'s plan: its rails on
    /// x = 0, climbed from -x, the wall and its top (a floor at 4 m) on +x,
    /// stepped off at x = 1.
    fn ladder_wall(
        frame: pbd_core::settlement::pieces::Frame,
        bottom: f32,
        top: f32,
    ) -> pbd_core::settlement::pieces::BuildingSolids {
        use pbd_core::settlement::pieces::{BuildingSolids, Solid, Surface};
        let outline = vec![
            Vec2::new(0.2, -1.5),
            Vec2::new(3.0, -1.5),
            Vec2::new(3.0, 1.5),
            Vec2::new(0.2, 1.5),
        ];
        BuildingSolids {
            frame,
            reach_m: 30.0,
            solids: vec![Solid {
                outline: outline.clone(),
                y0: bottom,
                y1: top - 0.1,
            }],
            roof_plan: Vec::new(),
            surfaces: vec![
                Surface::Floor {
                    outline,
                    top,
                    bottom,
                },
                Surface::Ladder {
                    at: Vec2::ZERO,
                    face: Vec2::NEG_X,
                    half_width: 0.25,
                    bottom,
                    top,
                    landing: Vec2::new(1.0, 0.0),
                },
            ],
            doors: Vec::new(),
            rooms: Default::default(),
            lights: Vec::new(),
            top_m: 0.0,
            furniture: Vec::new(),
        }
    }

    /// `vehicle-yards` design 10, "The staging's ladder": a walker at a
    /// ladder's foot pressing toward it climbs it and steps off onto the
    /// wall's top; walking back out over it from the top, it climbs down
    /// to the ground. In the air only for the step off at the top.
    #[test]
    fn a_walker_climbs_an_upright_ladder_onto_the_top_and_back_down() {
        use pbd_core::settlement::pieces::Frame;
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let up = flat.normalize();
        let heading = up.any_orthonormal_vector();
        let frame = Frame {
            origin: up * terrain.sample(up).floor_radius,
            x: heading,
            y: up,
            z: heading.cross(up),
        };
        let wall = ladder_wall(frame, 0.0, 4.0);
        let mut app = app_with_terrain_at(terrain, flat);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 64.0,
        )));
        app.insert_resource(Structures(vec![wall.clone()]));
        stand_in(&mut app, &wall, -1.2, 0.0, 0.0);
        let climbed = walk_house(
            &mut app,
            &wall,
            |_| Vec2::X,
            |l| l.y >= 3.95 && l.x > 0.5,
            900,
        );
        assert!(
            climbed.end.y >= 3.95 && climbed.end.x > 0.5,
            "reached {} in {} ticks",
            climbed.end,
            climbed.ticks
        );
        // In the air only for the eased step off at the top (0.4 s, as the
        // water climb's).
        assert!(
            climbed.airborne <= 32,
            "{} ticks in the air going up",
            climbed.airborne
        );
        // Settle on the top, then walk back out over the ladder.
        for _ in 0..10 {
            app.update();
        }
        let down = walk_house(
            &mut app,
            &wall,
            |_| Vec2::NEG_X,
            |l| l.y < 0.1 && l.x < 0.0,
            900,
        );
        assert!(
            down.end.y < 0.1 && down.end.x < 0.0,
            "down to {} in {} ticks",
            down.end,
            down.ticks
        );
        assert!(
            down.most_rise < 0.12,
            "a jump of {} m going down",
            down.most_rise
        );
    }

    /// `vehicle-yards` design 20, a scaffold's boards are one-way platforms
    /// (the owner: "you can jump up and your head would go through a
    /// platform but your feet would land on it"): a jump from under one
    /// passes up through it and lands on it, standing on it holds, and
    /// walking off its side falls to the ground.
    #[test]
    fn a_walker_jumps_up_through_a_platform_lands_on_it_and_walks_off_it() {
        use pbd_core::settlement::pieces::{BuildingSolids, Frame, Surface};
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let up = flat.normalize();
        let heading = up.any_orthonormal_vector();
        let frame = Frame {
            origin: up * terrain.sample(up).floor_radius,
            x: heading,
            y: up,
            z: heading.cross(up),
        };
        let board = BuildingSolids {
            frame,
            reach_m: 30.0,
            solids: Vec::new(),
            roof_plan: Vec::new(),
            surfaces: vec![Surface::Platform {
                outline: vec![
                    Vec2::new(-1.0, -1.0),
                    Vec2::new(1.0, -1.0),
                    Vec2::new(1.0, 1.0),
                    Vec2::new(-1.0, 1.0),
                ],
                top: 2.0,
            }],
            doors: Vec::new(),
            rooms: Default::default(),
            lights: Vec::new(),
            top_m: 0.0,
            furniture: Vec::new(),
        };
        let mut app = app_with_terrain_at(terrain, flat);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 64.0,
        )));
        app.insert_resource(Structures(vec![board.clone()]));
        stand_in(&mut app, &board, 0.0, 0.0, 0.0);
        let body = app.world().resource::<WalkingState>().body;
        let feet = |app: &App| {
            frame.local(app.world().get::<Position>(body).unwrap().0).y - HALF_HEIGHT - CONTACT_SKIN
        };
        // Stood under it, nothing stops the head.
        for _ in 0..10 {
            app.update();
        }
        assert!(feet(&app).abs() < 0.05, "under it: feet at {}", feet(&app));
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset(KeyCode::Space);
        let mut highest = 0.0f32;
        for _ in 0..128 {
            app.update();
            highest = highest.max(feet(&app));
        }
        assert!(
            highest > 2.0,
            "the jump went through: feet rose to {highest}"
        );
        let on = feet(&app);
        assert!((on - 2.0).abs() < 0.05, "landed on it: feet at {on}");
        // Standing holds.
        for _ in 0..64 {
            app.update();
        }
        assert!((feet(&app) - 2.0).abs() < 0.05, "held at {}", feet(&app));
        assert!(app.world().get::<GroundState>(body).unwrap().grounded);
        // Off its side, down to the ground.
        let off = walk_house(&mut app, &board, |_| Vec2::X, |l| l.x > 2.0, 400);
        for _ in 0..64 {
            app.update();
        }
        assert!(off.end.x > 1.5, "walked to {}", off.end);
        assert!(
            feet(&app).abs() < 0.1,
            "fell to the ground: feet at {}",
            feet(&app)
        );
    }

    /// The same ladder up a bank three layers over a pool, which no swimmer
    /// climbs out onto (`swimming` 4): a swimmer pressing toward the ladder
    /// takes hold and climbs out of the water onto the bank.
    #[test]
    fn a_swimmer_climbs_out_of_the_water_by_a_ladder() {
        use pbd_core::settlement::pieces::{Frame, Surface};
        let pool = pool_rows(&[-4, 3], false);
        let up = pool.w;
        let frame = Frame {
            origin: up * pool.surface,
            x: pool.into,
            y: up,
            z: pool.into.cross(up),
        };
        // Its rails a metre toward the bank, in the water; the bank's top 3 m
        // over the surface, the bed 4 m under it.
        let mut wall = ladder_wall(frame, -4.0, 3.0);
        wall.solids.clear();
        wall.surfaces
            .retain(|s| matches!(s, Surface::Ladder { .. }));
        if let Some(Surface::Ladder { at, landing, .. }) = wall.surfaces.first_mut() {
            *at = Vec2::new(1.0, 0.0);
            *landing = Vec2::new(3.0, 0.0);
        }
        let mut app = app_with_terrain_at(pool.terrain, up);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 64.0,
        )));
        app.insert_resource(Structures(vec![wall.clone()]));
        let walker = place_at(&mut app, up * (pool.surface - 1.0 + HALF_HEIGHT), false);
        {
            let mut state = app.world_mut().resource_mut::<WalkingState>();
            state.up = up;
            state.heading = tangent_heading(pool.into, up);
            state.pitch = 0.0;
            state.captured = true;
            state.scripted = true;
        }
        let out = walk_house(
            &mut app,
            &wall,
            |_| Vec2::X,
            |l| l.y >= 2.95 && l.x > 2.0,
            900,
        );
        assert!(
            out.end.y >= 2.95 && out.end.x > 2.0,
            "reached {} in {} ticks",
            out.end,
            out.ticks
        );
        let _ = walker;
    }

    /// The bot's route model asks the walker (`WalkQuery::passes`) for a
    /// climb: a layer up or down a ladder passes where the walker's grip
    /// holds a body at both blocks, off its top onto the landing passes,
    /// and the same climb anywhere else is refused.
    #[test]
    fn the_route_models_ladder_climbs_are_the_walkers_grip() {
        use pbd_core::column::{layer_altitude, layer_at};
        use pbd_core::settlement::pieces::{BuildingSolids, Frame, Surface};
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let w = pbd_core::roads::nearest_key(flat).expect("a cell");
        let centre = pbd_core::cell_key::key_direction(w).unwrap();
        let floor = terrain.sample(centre).floor_radius;
        let g = layer_at(floor - planet_radius()).unwrap();
        let heading = centre.any_orthonormal_vector();
        let frame = Frame {
            origin: centre * (planet_radius() + layer_altitude(g)),
            x: heading,
            y: centre,
            z: heading.cross(centre),
        };
        // Held at the cell's centre, 6 m up, stepped off 2.5 m along x.
        let ladder = BuildingSolids {
            frame,
            reach_m: 30.0,
            solids: Vec::new(),
            roof_plan: Vec::new(),
            surfaces: vec![Surface::Ladder {
                at: Vec2::new(0.35, 0.0),
                face: Vec2::NEG_X,
                half_width: 0.25,
                bottom: 0.0,
                top: 6.0,
                landing: Vec2::new(2.5, 0.0),
            }],
            doors: Vec::new(),
            rooms: Default::default(),
            lights: Vec::new(),
            top_m: 0.0,
            furniture: Vec::new(),
        };
        let builds = PlayerStructures(vec![ladder]);
        let meets = Meets {
            builds: Some(&builds),
            ..Meets::default()
        };
        let q = WalkQuery::of(&terrain, meets);
        let g = g as u16;
        for l in g..g + 6 {
            assert_eq!(q.passes((w, l), (w, l + 1)), Ok(()), "up from {l}");
            assert_eq!(q.passes((w, l + 1), (w, l)), Ok(()), "down from {l}");
        }
        assert!(q.passes((w, g + 6), (w, g + 8)).is_err(), "past the top");
        let landing = (centre + heading * (2.5 / planet_radius())).normalize();
        let off = pbd_core::roads::nearest_key(landing).unwrap();
        assert_ne!(off, w);
        assert_eq!(q.passes((w, g + 6), (off, g + 6)), Ok(()), "off the top");
        // No ladder in the next cell: no climb there.
        assert!(q.passes((off, g + 1), (off, g + 2)).is_err());
        // A one-way platform's block is stood on, as the walker stands on
        // it, and the block under it is open (design 20).
        let board = BuildingSolids {
            frame,
            reach_m: 30.0,
            solids: Vec::new(),
            roof_plan: Vec::new(),
            surfaces: vec![Surface::Platform {
                outline: vec![
                    Vec2::new(-1.0, -1.0),
                    Vec2::new(1.0, -1.0),
                    Vec2::new(1.0, 1.0),
                    Vec2::new(-1.0, 1.0),
                ],
                top: layer_altitude(usize::from(g) + 2) - layer_altitude(usize::from(g)) - 0.05,
            }],
            doors: Vec::new(),
            rooms: Default::default(),
            lights: Vec::new(),
            top_m: 0.0,
            furniture: Vec::new(),
        };
        let boards = PlayerStructures(vec![board]);
        let q = WalkQuery::of(
            &terrain,
            Meets {
                builds: Some(&boards),
                ..Meets::default()
            },
        );
        assert!(q.piece_solid(w, g + 1), "the platform's block");
        assert!(!q.piece_solid(w, g), "under it is open");
    }

    /// A refused move slides (`tenebris-towns` section 5): brushing a wall at
    /// 8.6 degrees for a second, the walker slides on along it (the mockup
    /// went 7.35 m), never into it.
    #[test]
    fn a_walker_brushing_a_wall_slides_along_it() {
        use pbd_core::settlement::pieces::{BuildingSolids, Frame, Solid};
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let up = flat.normalize();
        let heading = up.any_orthonormal_vector();
        let frame = Frame {
            origin: up * terrain.sample(up).floor_radius,
            x: heading,
            y: up,
            z: heading.cross(up),
        };
        let wall = BuildingSolids {
            frame,
            reach_m: 30.0,
            solids: vec![Solid {
                outline: vec![
                    Vec2::new(2.9, -20.0),
                    Vec2::new(3.1, -20.0),
                    Vec2::new(3.1, 20.0),
                    Vec2::new(2.9, 20.0),
                ],
                y0: 0.0,
                y1: 3.0,
            }],
            roof_plan: Vec::new(),
            surfaces: Vec::new(),
            doors: Vec::new(),
            rooms: Default::default(),
            lights: Vec::new(),
            top_m: 3.0,
            furniture: Vec::new(),
        };
        let mut app = app_with_terrain_at(terrain, flat);
        app.insert_resource(Structures(vec![wall.clone()]));
        stand_in(&mut app, &wall, 2.55, 0.0, -8.0);
        let a = 8.6f32.to_radians();
        let brush = Vec2::new(a.sin(), a.cos());
        let mut deepest = f32::MIN;
        let walk = walk_house(
            &mut app,
            &wall,
            |_| brush,
            |l| {
                deepest = deepest.max(l.x);
                false
            },
            60,
        );
        assert!(
            walk.end.z > -8.0 + 6.0,
            "slid {} m along the wall",
            walk.end.z + 8.0
        );
        assert!(
            deepest < 2.9 - BODY_RADIUS + 0.05,
            "into the wall to {deepest}"
        );
    }

    /// `player-building` task 4.4: the village's cottage, charted by the
    /// blueprint slot's own `blueprint` on the real cells and filled whole,
    /// cut as the game cuts the player's builds (`builds::cut_plots`), is
    /// walked into through its doorway; the same walk at one of its solid
    /// walls is stopped outside.
    #[test]
    fn a_cottage_blueprint_filled_is_walked_into_through_its_doorway() {
        use pbd_core::building::blueprint::{blueprint, plain};
        use pbd_core::building::{Opening, Piece, Shape};
        use std::collections::{BTreeMap, BTreeSet};
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let template = crate::towns::load_template("village");
        let kits = crate::towns::load_kits();
        let def = template
            .buildings
            .iter()
            .find(|b| b.name == "Cottage")
            .expect("the village's cottage")
            .clone();
        let kit = kits.get(&def.kit).expect("its kit");
        assert!(plain(&def, kit), "a blueprint the slot offers");
        // Off the test land's pentagon, on the same flat cell.
        let site = (flat + flat.any_orthonormal_vector() * (25.0 / planet_radius())).normalize();
        let patch = crate::builds::patch_round(site, crate::builds::PATCH_REACH_M);
        let at = patch.nearest(site).unwrap();
        // The ground floor on the ground's first air layer, as the slot sets
        // it over the heightfield (`build_mode::ground_top`).
        let surface = terrain.sample(site).floor_radius - planet_radius();
        let base = (pbd_core::column::layer_at(surface - 0.5).unwrap() + 1) as u16;
        let pieces = blueprint(&patch, &def, kit, at, 0, base).expect("charted");
        let floors: BTreeSet<u32> = pieces
            .iter()
            .filter(|p| matches!(p.shape, Shape::Floor { .. }))
            .flat_map(|p| p.shape.cells())
            .collect();
        let walls: Vec<(u32, u32, Opening)> = pieces
            .iter()
            .filter_map(|p| match p.shape {
                Shape::Wall { a, b, opening, .. } if floors.contains(&a) != floors.contains(&b) => {
                    Some(if floors.contains(&a) {
                        (a, b, opening)
                    } else {
                        (b, a, opening)
                    })
                }
                _ => None,
            })
            .collect();
        let door = walls
            .iter()
            .find(|w| w.2 == Opening::Door)
            .copied()
            .expect("a doorway");
        let blank = walls
            .iter()
            .find(|w| w.2 == Opening::None && w.0 == door.0)
            .copied()
            .expect("a solid wall of the same room");
        let map: BTreeMap<u64, Piece> = pieces.iter().map(|p| (p.id(), p.clone())).collect();
        let records = crate::saves::WorldSave::memory_only().records;
        let cuts = crate::builds::cut_plots(&map, &kits, &|_| 2.0, &records, &|_| Some(base));
        assert_eq!(cuts.len(), 1, "one house");
        let house = cuts[0].solids.clone();
        let plan = |key: u32| {
            let d = pbd_core::cell_key::key_direction(key).unwrap();
            let l = house.frame.local(d * house.frame.origin.length());
            Vec2::new(l.x, l.z)
        };
        let feet = surface - (house.frame.origin.length() - planet_radius()) + 0.05;
        let walk_in = |(inside, outside, _): (u32, u32, Opening)| {
            let (into, from) = (plan(inside), plan(outside));
            let mut app = app_with_terrain_at(PlanetContact::test_flat_land(5).0, flat);
            app.insert_resource(Structures(vec![house.clone()]));
            stand_in(&mut app, &house, from.x, feet, from.y);
            let w = walk_house(
                &mut app,
                &house,
                move |at| (into - at).normalize_or_zero(),
                move |l| (Vec2::new(l.x, l.z) - into).length() < 0.4,
                240,
            );
            (Vec2::new(w.end.x, w.end.z) - into).length()
        };
        let through = walk_in(door);
        assert!(
            through < 0.4,
            "in through the doorway: {through} m from the middle"
        );
        let stopped = walk_in(blank);
        assert!(stopped > 1.0, "the solid wall held: {stopped} m out");
    }

    /// A door (slice 2b): shut, it stops the walker at its doorway; E in
    /// reach opens it, the player's record goes to the save, and the same
    /// walk goes in.
    #[test]
    fn a_shut_door_stops_the_walker_and_e_opens_it_into_the_save() {
        use crate::towns::{TownDoor, use_doors};
        let (terrain, flat, house) = village_house("Fieldstone house");
        let leaf = house.doors[0].clone();
        let (out, middle) = (leaf.out, leaf.middle);
        // How far in past the doorway's middle, along the way in.
        let inward = move |l: Vec3| (Vec2::new(l.x, l.z) - middle).dot(-out);
        let mut app = app_with_terrain_at(terrain, flat);
        app.insert_resource(Structures(vec![house.clone()]))
            .insert_resource(crate::towns::Towns::standing_alone(1, 1))
            .insert_resource(crate::saves::WorldSave::memory_only())
            .add_systems(Update, use_doors);
        let record = pbd_core::settlement::record::door_id(1 << 16, leaf.index);
        app.world_mut().spawn(TownDoor {
            site: 1,
            building: 0,
            door: 0,
            record,
            angle: 0.0,
        });
        let outside = middle + out * 2.0;
        stand_in(&mut app, &house, outside.x, 0.0, outside.y);
        let shut = walk_house(&mut app, &house, move |_| -out, |_| false, 90);
        // The leaf hangs at the wall's inner face, so the body steps into the
        // doorway's reveal and stops against it, short of the middle.
        assert!(
            inward(shut.end) < 0.0,
            "stopped at the shut door: {} m in",
            inward(shut.end)
        );

        let near = middle + out * 1.0;
        stand_in(&mut app, &house, near.x, 0.0, near.y);
        let body = app.world().resource::<WalkingState>().body;
        let p = app.world().get::<Position>(body).unwrap().0;
        let f = house.frame;
        app.world_mut()
            .resource_mut::<WalkingState>()
            .face(p.normalize(), f.x * -out.x + f.z * -out.y);
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyF);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyF);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear_just_pressed(KeyCode::KeyF);
        assert!(
            app.world().resource::<Structures>().0[0].doors[0].open,
            "F opened it"
        );
        let save = app.world().resource::<crate::saves::WorldSave>();
        assert!(
            pbd_core::settlement::record::door_open(&save.records, record),
            "the player's door record is in the save"
        );
        let open = walk_house(&mut app, &house, move |_| -out, |l| inward(l) > 1.5, 90);
        assert!(inward(open.end) > 1.5, "went in: {} m", inward(open.end));
    }

    /// `townsfolk` task 3.1: walking straight at a working smith (his
    /// circle 0.28 m round, a hand's breadth off the walker's line) the
    /// walker slides round him, and at no tick overlaps him.
    #[test]
    fn walking_into_a_working_smith_slides_round_him() {
        use crate::townsfolk::TownsfolkSolids;
        use pbd_core::townsfolk::SOLID_RADIUS_M;
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let mut app = app_with_terrain_at(terrain, flat);
        for _ in 0..30 {
            app.update();
        }
        let body = app.world().resource::<WalkingState>().body;
        let o = crate::sim_origin::origin_of(app.world());
        let start = o.to_world(app.world().get::<Position>(body).unwrap().0).pos;
        let up = start.normalize();
        let ahead = (DVec3::Y - up * DVec3::Y.dot(up)).normalize();
        let side = up.cross(ahead);
        let feet = start - up * f64::from(HALF_HEIGHT) + ahead * 3.0 + side * 0.08;
        app.insert_resource(TownsfolkSolids(vec![feet]));
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let flat_of = |p: DVec3| {
            let d = p - feet;
            d - up * d.dot(up)
        };
        let mut closest = f64::MAX;
        for _ in 0..120 {
            app.world_mut()
                .resource_mut::<WalkingState>()
                .face(up.as_vec3(), ahead.as_vec3());
            app.update();
            let o = crate::sim_origin::origin_of(app.world());
            let p = o.to_world(app.world().get::<Position>(body).unwrap().0).pos;
            closest = closest.min(flat_of(p).length());
        }
        let o = crate::sim_origin::origin_of(app.world());
        let end = o.to_world(app.world().get::<Position>(body).unwrap().0).pos;
        let reach = f64::from(SOLID_RADIUS_M + BODY_RADIUS);
        assert!(
            closest > reach - 0.01,
            "into the smith to {closest} (reach {reach})"
        );
        assert!(
            (end - start).dot(ahead) > 4.0,
            "slid past him: {} m along",
            (end - start).dot(ahead)
        );
    }

    /// A sloop's deck standing on the flat test land as the walker's one
    /// ship deck, its layer 0's foot at the land; the test moves it.
    fn sloop_deck() -> (App, pbd_core::settlement::pieces::BuildingSolids, Entity) {
        use pbd_core::settlement::pieces::Frame;
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let site = (flat + flat.any_orthonormal_vector() * (25.0 / planet_radius())).normalize();
        let floor = terrain.sample(site).floor_radius;
        let x = site.any_orthonormal_vector();
        let frame = Frame {
            origin: site * floor,
            x,
            y: site,
            z: x.cross(site),
        };
        let config = pbd_core::vehicle::hex_ship::ShipConfig::shipped().unwrap();
        let design = config.preset("sloop").unwrap();
        let solids = crate::ships::cut_deck(&config, &design, frame);
        let mut app = app_with_terrain_at(terrain, flat);
        let ship = app.world_mut().spawn_empty().id();
        app.insert_resource(crate::ships::ShipDecks {
            list: vec![crate::ships::ShipDeck {
                ship,
                solids: solids.clone(),
                motion: crate::ships::Motion {
                    then: frame,
                    now: frame,
                },
            }],
            carrying: None,
        });
        (app, solids, ship)
    }

    /// The deck turned `angle` about its frame's up through its origin.
    fn turn_deck(app: &mut App, rest: &pbd_core::settlement::pieces::Frame, angle: f32) {
        let q = Quat::from_axis_angle(rest.y, angle);
        let now = pbd_core::settlement::pieces::Frame {
            origin: rest.origin,
            x: q * rest.x,
            y: rest.y,
            z: q * rest.z,
        };
        let mut decks = app.world_mut().resource_mut::<crate::ships::ShipDecks>();
        let d = &mut decks.list[0];
        d.motion.then = d.motion.now;
        d.motion.now = now;
        d.solids.frame = now;
    }

    /// The helm's place on the sloop's deck, in its frame: the wheel's
    /// cell's middle at its foot.
    fn sloop_helm() -> Vec3 {
        let config = pbd_core::vehicle::hex_ship::ShipConfig::shipped().unwrap();
        let design = config.preset("sloop").unwrap();
        crate::ships::helm_point(&design).unwrap() - Vec3::Y
    }

    /// `vehicle-yards` 11.4 (the cog's `player/walking`, standing through a
    /// turn): a walker set on a hex ship's deck while it turns a quarter
    /// round in ten seconds stands where it was on the deck, held by it all
    /// the way.
    #[test]
    fn a_walker_stands_on_a_hex_ships_deck_through_a_quarter_turn() {
        let (mut app, ship, entity) = sloop_deck();
        let at = sloop_helm() + Vec3::new(0.0, 0.0, 1.5);
        stand_in(&mut app, &ship, at.x, at.y, at.z);
        let body = app.world().resource::<WalkingState>().body;
        let p = app.world().get::<Position>(body).unwrap().0;
        app.world_mut()
            .entity_mut(body)
            .insert(Transform::from_translation(p));
        app.world_mut().get_mut::<GroundState>(body).unwrap().on = Some(Piece::Ship(entity));
        let rest = ship.frame;
        let ticks = 600;
        for k in 1..=ticks {
            turn_deck(
                &mut app,
                &rest,
                std::f32::consts::FRAC_PI_2 * k as f32 / ticks as f32,
            );
            app.update();
            let ground = app.world().get::<GroundState>(body).unwrap();
            assert!(
                ground.grounded && ground.on == Some(Piece::Ship(entity)),
                "let go at tick {k}"
            );
        }
        let f = app.world().resource::<crate::ships::ShipDecks>().list[0]
            .motion
            .now;
        assert!(f.x.angle_between(rest.x) > 1.5, "the deck turned");
        let p = app.world().get::<Position>(body).unwrap().0;
        let mut local = f.local(p);
        local.y -= HALF_HEIGHT + CONTACT_SKIN;
        assert!(
            local.distance(at) < 0.02,
            "on the deck at {local}, set at {at}"
        );
    }

    /// `vehicle-yards` 11.4 (the cog's over the side): a walker walks off a
    /// turning hex ship's deck, leaves it with the deck's way kept as
    /// drift, and lands on the ground with it gone.
    #[test]
    fn a_walker_leaves_a_turning_hex_ships_deck_with_its_way() {
        let (mut app, ship, entity) = sloop_deck();
        let at = sloop_helm() + Vec3::new(0.0, 0.0, 1.5);
        stand_in(&mut app, &ship, at.x, at.y, at.z);
        let body = app.world().resource::<WalkingState>().body;
        let p = app.world().get::<Position>(body).unwrap().0;
        app.world_mut()
            .entity_mut(body)
            .insert(Transform::from_translation(p));
        app.world_mut().get_mut::<GroundState>(body).unwrap().on = Some(Piece::Ship(entity));
        let rest = ship.frame;
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let mut left = None;
        let mut landed = false;
        for k in 1..=600 {
            turn_deck(&mut app, &rest, 0.2 * k as f32 / 60.0);
            let f = app.world().resource::<crate::ships::ShipDecks>().list[0]
                .motion
                .now;
            let p = app.world().get::<Position>(body).unwrap().0;
            // Toward starboard, over the side.
            app.world_mut()
                .resource_mut::<WalkingState>()
                .face(p.normalize(), f.x);
            app.update();
            let ground = app.world().get::<GroundState>(body).unwrap();
            if left.is_none() && ground.on.is_none() {
                left = Some(ground.drift.length());
            }
            if left.is_some() && ground.grounded && ground.on.is_none() {
                landed = ground.drift == Vec3::ZERO;
                break;
            }
        }
        let left = left.expect("walked off the deck");
        assert!(left > 0.05, "left with the deck's way: {left} m/s");
        assert!(landed, "landed with the way gone");
    }
    /// `vehicle-yards` design 18 (the owner: "built ship layers is missing
    /// collision, please let me stand"): a ship site's built layer is a deck
    /// on the walker's own path. A walker set on the keel layer stands and
    /// walks along it toward the bow; set over a ghost layer it falls
    /// through it onto the built layer.
    #[test]
    fn a_walker_stands_on_a_ship_sites_built_layer_and_falls_through_a_ghost() {
        use pbd_core::settlement::pieces::Frame;
        use pbd_core::vehicle::hex_ship::build::ShipSite;
        use pbd_core::vehicle::hex_ship::record::ShipPose;
        use pbd_core::vehicle::hex_ship::{Block, float};
        let (terrain, flat) = PlanetContact::test_flat_land(5);
        let at = (flat + flat.any_orthonormal_vector() * (25.0 / planet_radius())).normalize();
        // Held a few metres over the ground, as on its keel blocks.
        let floor = terrain.sample(at).floor_radius + 3.0;
        let x = at.any_orthonormal_vector();
        let frame = Frame {
            origin: at * floor,
            x,
            y: at,
            z: x.cross(at),
        };
        let config = pbd_core::vehicle::hex_ship::ShipConfig::shipped().unwrap();
        let design = config.preset("sloop").unwrap();
        let pose = ShipPose {
            position: frame.origin.as_dvec3(),
            orientation: bevy::math::DQuat::IDENTITY,
            velocity: bevy::math::DVec3::ZERO,
            angular_velocity: bevy::math::DVec3::ZERO,
        };
        let mut site = ShipSite::new(1, &config, &design, pose);
        let keel = site.layers()[0];
        site.strike(keel).unwrap();
        let (built, ghost) = site.split();
        assert!(!ghost.is_empty());
        let solids = crate::ships::cut_deck(&config, &built, frame);
        let mut app = app_with_terrain_at(terrain, flat);
        let entity = app.world_mut().spawn_empty().id();
        app.insert_resource(crate::ships::ShipDecks {
            list: vec![crate::ships::ShipDeck {
                ship: entity,
                solids: solids.clone(),
                motion: crate::ships::Motion {
                    then: frame,
                    now: frame,
                },
            }],
            carrying: None,
        });
        // The aftmost keel cell, its top one layer up.
        let aft = *built
            .cells
            .iter()
            .filter(|(c, b)| c.layer == keel && **b == Block::Keel)
            .map(|(c, _)| c)
            .min_by_key(|c| c.q)
            .expect("a keel cell");
        let foot = float::cell_foot(aft).as_vec3();
        let top = foot.y + 1.0;
        let body = app.world().resource::<WalkingState>().body;
        stand_in(&mut app, &solids, foot.x, top, foot.z);
        for _ in 0..30 {
            app.update();
        }
        let local = |app: &App| {
            let p = app.world().get::<Position>(body).unwrap().0;
            frame.local(p) - Vec3::Y * (HALF_HEIGHT + CONTACT_SKIN)
        };
        assert!(
            (local(&app).y - top).abs() < 0.1,
            "stands on the built layer: feet at {}, its top {top}",
            local(&app).y
        );
        // Walk toward the bow (-z in the frame) along the keel.
        app.world_mut().resource_mut::<WalkingState>().captured = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let start = local(&app);
        for _ in 0..40 {
            let p = app.world().get::<Position>(body).unwrap().0;
            app.world_mut()
                .resource_mut::<WalkingState>()
                .face(p.normalize(), -frame.z);
            app.update();
            assert!(
                (local(&app).y - top).abs() < 0.15,
                "kept on the built layer walking: feet at {}",
                local(&app).y
            );
        }
        assert!(
            start.z - local(&app).z > 0.5,
            "walked along it: {start} to {}",
            local(&app)
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);
        // Over a ghost layer: set at the top of the layer above, the walker
        // falls through it to the built one.
        stand_in(&mut app, &solids, foot.x, top + 1.0, foot.z);
        for _ in 0..90 {
            app.update();
        }
        assert!(
            (local(&app).y - top).abs() < 0.1,
            "fell through the ghost to the built layer: feet at {}",
            local(&app).y
        );
    }
}

/// `world-frames` guards (design 6): the walker simulated in local space
/// with the origin following it steps as exactly far from the planet's
/// centre as at it, a rebase moves nothing and changes no velocity, and a
/// saved pose round-trips.
#[cfg(test)]
mod sim_origin_tests {
    use super::*;

    use crate::flight_view::FlightViewPlugin;
    use crate::sim_origin::{SimFrame, SimOriginPlugin, origin_of};
    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::math::DVec3;
    use pbd_core::world_frame::{Rebase, WorldPos};

    fn app(follow: bool, walk_speed: f32) -> App {
        let mut app = crate::headless_app();
        app.insert_resource(PlanetContact::test_planet(5))
            .insert_resource(crate::config::WaterSettings::default())
            .insert_resource(CelestialScene::planet_at_origin(
                planet_radius() as f64,
                1.0,
            ))
            .insert_resource(FlightViewConfig {
                minimum_clearance: EYE_HEIGHT,
                ..default()
            })
            .insert_resource(WalkingConfig {
                walk_speed,
                ..default()
            })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .add_plugins((FlightViewPlugin, WalkingPlugin));
        if follow {
            app.add_plugins(SimOriginPlugin);
        }
        app.finish();
        app.cleanup();
        app.update();
        app
    }

    fn walker(app: &mut App) -> (Vec3, Vec3) {
        let mut q = app
            .world_mut()
            .query_filtered::<(&Position, &LinearVelocity), With<Walker>>();
        let (p, v) = q.single(app.world()).unwrap();
        (p.0, v.0)
    }

    /// Walk at `speed` for `ticks` physics steps: the worst per-step error
    /// of the move along the ground against `v dt`, the worst jump at a
    /// rebase, and how many rebases there were.
    fn walk(follow: bool, speed: f32, ticks: usize) -> (f64, f64, u32) {
        let mut app = app(follow, speed);
        app.world_mut().resource_mut::<WalkingState>().scripted = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let dt = 1.0 / crate::FIXED_HZ;
        let mut last: Option<(DVec3, Vec3, DVec3)> = None;
        let (mut worst, mut worst_at_rebase, mut rebases) = (0.0f64, 0.0f64, 0);
        for tick in 0..ticks {
            app.update();
            let (p, v) = walker(&mut app);
            let o = origin_of(app.world());
            let world = o.to_world(p).pos;
            if let Some((was, was_v, was_origin)) = last
                && tick > 30
                && (v.length() - speed).abs() < 0.01 * speed
                && (v - was_v).length() < 0.01 * speed
            {
                let e = (world - was) - (v.as_dvec3() * dt);
                let up = world.normalize();
                let along = (e - up * e.dot(up)).length();
                worst = worst.max(along);
                if o.origin != was_origin {
                    rebases += 1;
                    worst_at_rebase = worst_at_rebase.max(along);
                }
            }
            last = Some((world, v, o.origin));
        }
        (worst, worst_at_rebase, rebases)
    }

    #[test]
    fn a_slow_walk_far_from_the_centre_steps_exactly_and_never_jumps_at_a_rebase() {
        let (local, _, _) = walk(true, 1.0, 900);
        eprintln!("GUARD walker 1 m/s, local: worst {local:.3e} m/step");
        assert!(local < 1e-5, "{local}");
        // Across a 128 m cell: 8 m/s for 50 s (the test planet's terraces
        // stop it well short of 400 m).
        let (fast, at_rebase, rebases) = walk(true, 8.0, 3000);
        eprintln!(
            "GUARD walker 8 m/s, local: worst {fast:.3e} m/step, at a rebase {at_rebase:.3e}, {rebases} rebases"
        );
        assert!(rebases >= 1, "the walk crossed a cell: {rebases}");
        assert!(fast < 2e-5 && at_rebase < 2e-5, "{fast} {at_rebase}");
        // The same walk planet-centred (the origin held), measured.
        let (planet, _, _) = walk(false, 1.0, 400);
        eprintln!("GUARD walker 1 m/s, planet-centred: worst {planet:.3e} m/step");
        assert!(planet > 1e-5, "{planet}");
    }

    /// A rebase changes representation only: every body's planet-frame
    /// point and the walker's ground state stay where they were, to a
    /// micrometre, and no velocity changes.
    #[test]
    fn a_rebase_moves_no_body_and_changes_no_velocity() {
        let mut app = app(true, 8.0);
        for _ in 0..10 {
            app.update();
        }
        let world = app.world_mut();
        let o = origin_of(world);
        let bodies = |world: &mut World| -> Vec<(DVec3, Vec3)> {
            let o = origin_of(world);
            world
                .query_filtered::<(&Position, &LinearVelocity), With<RigidBody>>()
                .iter(world)
                .map(|(p, v)| (o.to_world(p.0).pos, v.0))
                .collect()
        };
        let ground = |world: &mut World| {
            let o = origin_of(world);
            let previous = world
                .query_filtered::<&GroundState, With<Walker>>()
                .single(world)
                .unwrap()
                .previous;
            o.to_world(previous).pos
        };
        let before = bodies(world);
        let ground_before = ground(world);
        assert!(before.len() >= 2, "the walker and the skiff");
        let delta = DVec3::new(128.0, -128.0, 128.0);
        crate::sim_origin::apply(
            world,
            Rebase {
                shift: delta.as_vec3(),
                delta,
            },
        );
        assert_eq!(origin_of(world).origin, o.origin + delta);
        let after = bodies(world);
        // The shift is exact; a shifted value rounds only to the f32 step at
        // its own new size (half of it per axis): 1e-6 m within 16 m of the
        // origin, 8e-6 m at 128 m.
        let new = origin_of(world);
        for ((p0, v0), (p1, v1)) in before.iter().zip(&after) {
            let local = new.to_local(WorldPos::new(crate::sim_origin::HOME, *p1));
            let step = (local.abs().max_element() * f32::EPSILON).max(1e-6) as f64;
            assert!((*p1 - *p0).length() < step, "{p0} {p1}");
            assert_eq!(v0, v1);
        }
        assert!((ground(world) - ground_before).length() < 1e-5);
        // And the physics frame moved with it, so gravity is unchanged.
        assert_eq!(
            world.resource::<crate::PhysicsFrame>().0.origin,
            o.origin + delta
        );
        // The simulation carries on from there.
        app.update();
    }

    /// `intro-cutscene` design 35: a world saved while the intro cutscene
    /// had pushed the walker onto a far world's ground (4.8 km over home's)
    /// opens with the walker stood on the ground under it; a walker saved
    /// on a cliff or in a jump opens where it was.
    #[test]
    fn a_walker_saved_far_over_its_ground_opens_on_it() {
        let app = app(true, 8.0);
        let ground = app.world().resource::<PlanetContact>();
        let up = Vec3::new(-0.42, 0.61, 0.67).normalize();
        let floor = ground.sample(up).radius;
        let near = up * (floor + 31.25);
        assert_eq!(put_on_ground_if_aloft(ground, near, up), near);
        let aloft = up * (floor + 4_847.6);
        let placed = put_on_ground_if_aloft(ground, aloft, up);
        assert!(
            (placed.length() - floor - HALF_HEIGHT).abs() < 3.0,
            "{} m over the ground",
            placed.length() - floor
        );
        assert!(placed.normalize().angle_between(up) < 1e-4);
    }

    /// A pose saved in the planet's frame, restored far from where the
    /// origin was, and saved again, is the same pose to the bit.
    #[test]
    fn a_saved_pose_round_trips_through_local_space() {
        let mut app = app(true, 8.0);
        let up = Vec3::new(-0.42, 0.61, 0.67).normalize();
        let pose = RestoredPose {
            position: up * (planet_radius() + 31.25),
            heading: Vec3::Y.cross(up).normalize(),
            pitch: 0.1,
        };
        restore(app.world_mut(), pose);
        let (p, _) = walker(&mut app);
        assert!(
            p.abs().max_element() <= 64.0,
            "local, within half a cell of the origin: {p}"
        );
        let saved = origin_of(app.world()).query_point(p);
        assert_eq!(saved, pose.position);
        let world = origin_of(app.world()).to_world(p);
        assert_eq!(world.frame, crate::sim_origin::HOME);
        assert!((world.pos - pose.position.as_dvec3()).length() < 1e-5);
        assert!(app.world().get_resource::<SimFrame>().is_some());
        let _ = WorldPos::new(crate::sim_origin::HOME, world.pos);
    }
}
