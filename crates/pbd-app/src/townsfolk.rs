//! The townspeople, in the world (`townsfolk` decisions 19 to 27): each
//! standing town's people derived by `pbd_core::townsfolk`, drawn as M5
//! version 9's Faces-tab figures, solid to the walker and lit by the field.
//!
//! - **Derived, never saved.** When a town stands, its people are laid from
//!   its template on its chart ([`on_stand`]); when it goes, they go.
//! - **Every person stands and is solid; the nearest are drawn.** Each frame
//!   every person of a standing town is placed (at their post, along their
//!   path, or where a caller drives them) and their circle is put in
//!   [`TownsfolkSolids`] for the walker. At most [`MAX_DRAWN`] within
//!   [`DRAW_M`] of the eye have a figure, faded in and out over [`FADE_S`].
//! - **One texture, two materials.** A figure's colours are swatches of one
//!   nearest-sampled atlas that also holds the mouth cells, so every figure
//!   is drawn with one opaque material and its mouth and happy eyes with one
//!   masked one (decision 21). Every mesh of a figure is a direct child of
//!   its root, which carries `LitByField`, `LitLikeTerrain` and `Faded`.
//! - **Drawn only.** The face and the body's motion read what happens to a
//!   person; nothing reads them.
//!
//! What other parts may use is [`Townsfolk`]'s `set_expression`, `play`,
//! `drive`, `release`, `placed` and `people`, and the [`TownPerson`] on
//! every drawn figure's root (decision 27).

#[cfg(test)]
mod tests;

use crate::field_light::{CrossFaded, Faded, LitByField, LitLikeTerrain};
use crate::planet::PlanetRenderFrame;
use bevy::asset::RenderAssetUsages;
use bevy::math::{Affine3A, DQuat, DVec3};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use pbd_core::furniture::walk::{Doorway, Route};
use pbd_core::townsfolk::face::{self, Act, Chosen, Expression, Face, FacePose, Mood, Mouth, Seen};
use pbd_core::townsfolk::face_card::{self, CardLook, FaceLod};
use pbd_core::townsfolk::figure::{self, Figure, Part};
use pbd_core::townsfolk::motion::{Body, Doing, Pose};
use pbd_core::townsfolk::{Person, PersonId, Placed, Work, look, people_of};
use pbd_core::world_frame::WorldPos;
use std::collections::HashMap;

pub use pbd_core::townsfolk::face::{Act as TownAct, Expression as TownExpression};

/// At most this many people have a figure at once, the nearest first.
pub const MAX_DRAWN: usize = 32;
/// Figures are drawn within this of the eye, m.
pub const DRAW_M: f32 = 60.0;
/// How long a figure takes to fade in or out, s.
pub const FADE_S: f32 = 0.8;
/// The site other players stand in (`multiplayer` design 24): one person
/// each, numbered by the player, drawn as townsfolk are and nothing else.
pub const PLAYERS_SITE: u32 = u32::MAX;
/// How fast a person turns to the way they go, s (decision 23).
const TURN_S: f64 = 0.12;
/// The far face card's depth bias, in the depth buffer's own steps
/// (`townsfolk` 15.2): a small push toward the eye over the 1 cm it already
/// stands proud of the head.
const CARD_DEPTH_BIAS: f32 = 1.0;
/// The card's number among a figure's parts ([`pose_parts`]).
const CARD: usize = 27;

/// A drawn person, on their figure's root.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct TownPerson {
    pub id: PersonId,
    pub role: String,
}

/// Every standing town's people's circles, for the walker (decision 25):
/// each one's feet, a planet point in f64.
#[derive(Resource, Clone, Debug, Default)]
pub struct TownsfolkSolids(pub Vec<DVec3>);

impl TownsfolkSolids {
    /// Whether a body at `centre` overlaps anyone.
    pub fn holds(&self, centre: DVec3, half_height: f32, radius: f32) -> bool {
        self.0
            .iter()
            .any(|f| pbd_core::townsfolk::overlaps(centre, half_height, radius, *f).is_some())
    }

    /// The way out of the nearest person it overlaps, a planet direction.
    pub fn push_normal(&self, centre: DVec3, half_height: f32, radius: f32) -> Option<Vec3> {
        self.0
            .iter()
            .filter_map(|f| {
                pbd_core::townsfolk::overlaps(centre, half_height, radius, *f)
                    .map(|n| ((centre - *f).length_squared(), n))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, n)| n.as_vec3())
    }
}

/// A person's state while their town stands.
struct Live {
    person: Person,
    mood: Mood,
    face: Face,
    body: Body,
    /// Where they are this frame, and the way they face (turned toward the
    /// way they go over [`TURN_S`]).
    placed: Placed,
    forward: DVec3,
    /// Where a caller stands them instead, and whether they are walking.
    driven: Option<Placed>,
    /// How they rest where they are driven: on a seat or a bed
    /// (`furniture` design 7).
    posture: Option<Posture>,
    /// A walk to a seat or bed, or back out (`furniture` design 11a).
    walk: Option<Walk>,
    /// The doorway they went in by, to walk out by.
    door: Option<Doorway>,
    chosen: Chosen,
    talking: bool,
    /// Where they stood when a talk began, and the town clock then: they
    /// hold there, turned to the player, until it ends
    /// (`playtest-fixes-2026-11-25` 1).
    held: Option<(Placed, f64)>,
    /// Seconds of the town clock spent talking: their round runs this far
    /// behind the town's, so after a talk they go on from where they
    /// stopped. In memory only.
    behind: f64,
    /// The centre of the body they stand on, planet frame: the planet's
    /// (zero) but for a visitor stood on another world (the intro
    /// cutscene's Quo at Sequoia, `intro-cutscene` design 23q).
    centre: DVec3,
}

/// The person id a player's figure stands as (`multiplayer` design 24).
pub fn player_id(player: u32) -> PersonId {
    PersonId {
        site: PLAYERS_SITE,
        index: player,
    }
}

/// A seat's pose (`player-character` design 8): the legs' turn forward
/// from the hips, rad (negative is forward), their spread apart, rad, the
/// body's lean forward, rad, and where each hand goes in the figure's own
/// space (x across, y up, z forward, m from the hips), left first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ride {
    pub legs: [f32; 2],
    pub spread: f32,
    pub lean: f32,
    pub hands: [Option<Vec3>; 2],
}

/// How a person rests on a piece of furniture (`furniture` design 7): their
/// feet stood under a seat's place, or laid along a bed from its pillow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Posture {
    /// On a seat this high over the floor, m.
    Sit { seat_m: f32 },
    /// In a craft's seat or on a mount (`player-character` design 8): the
    /// hips where the person is driven, posed as the seat says.
    Ride(Ride),
    /// On a bed whose mattress is this high, m; laid from where they are
    /// driven (the pillow) along their forward.
    Lie { top_m: f32 },
    /// Between lying and standing (`intro-cutscene` design 44): `lie` 1
    /// is drawn exactly as [`Posture::Lie`] from where they are driven, 0
    /// standing there; between, the figure swings about its middle.
    Tip { lie: f32, top_m: f32 },
}

/// A walk under way: its route, when it set out on the town clock, and
/// where they rest at its end (none: released to their post or path).
struct Walk {
    route: Route,
    from: f64,
    end: Option<(DVec3, DVec3, Posture)>,
}

/// One standing town's people.
struct Folk {
    site: u32,
    live: Vec<Live>,
}

/// The townspeople of the standing towns, and their drawn figures.
#[derive(Resource, Default)]
pub struct Townsfolk {
    towns: Vec<Folk>,
    slots: Vec<Slot>,
    near: Vec<(f32, usize, usize)>,
    clock: f64,
    /// People whose figure is shown whole at once, never faded in
    /// ([`Townsfolk::show_now`]).
    instant: Vec<PersonId>,
}

impl Townsfolk {
    fn live_mut(&mut self, id: PersonId) -> Option<&mut Live> {
        self.towns
            .iter_mut()
            .find(|t| t.site == id.site)?
            .live
            .iter_mut()
            .find(|l| l.person.id == id)
    }

    fn live(&self, id: PersonId) -> Option<&Live> {
        self.towns
            .iter()
            .find(|t| t.site == id.site)?
            .live
            .iter()
            .find(|l| l.person.id == id)
    }

    /// A standing town's people, in its template's order.
    pub fn people(&self, site: u32) -> impl Iterator<Item = &Person> {
        self.towns
            .iter()
            .filter(move |t| t.site == site)
            .flat_map(|t| t.live.iter().map(|l| &l.person))
    }

    /// Every person of every standing town. Other players
    /// ([`PLAYERS_SITE`]) are not townsfolk to anything that asks.
    pub fn everyone(&self) -> impl Iterator<Item = &Person> {
        self.towns
            .iter()
            .filter(|t| t.site != PLAYERS_SITE)
            .flat_map(|t| t.live.iter().map(|l| &l.person))
    }

    /// Stand another player (`multiplayer` design 24) with their feet at
    /// `feet` (the planet's frame, f64), facing `forward`, walking or not:
    /// made the first time, with a look of their number in `tunic`, then
    /// driven.
    /// Stand a visitor on another body: its centre, planet frame (zero, the
    /// planet's own, puts them back), so their up is that body's.
    pub fn stand_on(&mut self, player: u32, centre: DVec3) {
        let id = player_id(player);
        for town in &mut self.towns {
            for l in &mut town.live {
                if l.person.id == id {
                    l.centre = centre;
                }
            }
        }
    }

    pub fn visit(
        &mut self,
        player: u32,
        feet: DVec3,
        forward: DVec3,
        walking: bool,
        chosen: Option<look::Look>,
        tunic: u32,
    ) {
        let id = PersonId {
            site: PLAYERS_SITE,
            index: player,
        };
        // A look changed (the player chose another): drawn again with it.
        if let (Some(chosen), Some(l)) = (chosen, self.live(id))
            && l.person.look != chosen
        {
            self.unvisit(player);
        }
        if self.live(id).is_none() {
            let seed = player.wrapping_mul(2_654_435_761).wrapping_add(17);
            // Their own character (`player-character`), or one rolled from
            // their number until it arrives.
            let look = chosen.unwrap_or_else(|| {
                look::generate(look::people_of_scene("fields"), seed, player, tunic)
            });
            // A visitor first stands on the planet: its centre is the
            // body's (zero, the planet's own), and their up is taken from
            // it in f64, as every other up here is (`up_of`).
            let centre = DVec3::ZERO;
            let up = up_of(feet - centre);
            let at = up.as_vec3();
            let person = Person {
                id,
                role: String::new(),
                spear: false,
                at,
                altitude_m: 0.0,
                facing: forward.as_vec3(),
                activity: pbd_core::townsfolk::Activity::Post { work: Work::Idle },
                look,
                seed,
            };
            let resting = person.look.resting;
            let placed = Placed {
                feet,
                forward,
                walking,
            };
            let live = Live {
                mood: Mood::new(resting),
                face: Face::new(seed, resting),
                body: Body::new(seed),
                forward,
                placed,
                driven: Some(placed),
                posture: None,
                walk: None,
                door: None,
                chosen: Chosen {
                    expression: resting,
                    focus: false,
                },
                talking: false,
                held: None,
                behind: 0.0,
                centre,
                person,
            };
            match self.towns.iter_mut().find(|t| t.site == PLAYERS_SITE) {
                Some(folk) => folk.live.push(live),
                None => self.towns.push(Folk {
                    site: PLAYERS_SITE,
                    live: vec![live],
                }),
            }
        }
        self.drive(id, feet, forward, walking);
    }

    /// A visiting player's figure shown whole from the frame it is built,
    /// with no fade in: the intro cutscene's aliens, there before its cut
    /// into the cabin (`intro-cutscene` design 30).
    pub fn show_now(&mut self, player: u32) {
        let id = PersonId {
            site: PLAYERS_SITE,
            index: player,
        };
        if !self.instant.contains(&id) {
            self.instant.push(id);
        }
    }

    /// The root of a visiting player's figure while it is drawn.
    pub fn figure(&self, player: u32) -> Option<Entity> {
        self.slots
            .iter()
            .find(|s| {
                s.who
                    .is_some_and(|id| id.site == PLAYERS_SITE && id.index == player)
            })
            .map(|s| s.root)
    }

    /// Another player gone: their figure fades out.
    pub fn unvisit(&mut self, player: u32) {
        if let Some(folk) = self.towns.iter_mut().find(|t| t.site == PLAYERS_SITE) {
            folk.live.retain(|l| l.person.id.index != player);
        }
    }

    /// Where a person is this frame: their feet in the planet's frame (f64)
    /// and the way they face.
    pub fn placed(&self, id: PersonId) -> Option<Placed> {
        self.live(id).map(|l| Placed {
            forward: l.forward,
            ..l.placed
        })
    }

    /// Hold an expression on a person for `seconds`, over what their mood
    /// would pick (a trader's smile on a trade); an expression with an act
    /// (delighted's hop) plays it. Whether the person stands.
    pub fn set_expression(&mut self, id: PersonId, expression: Expression, seconds: f32) -> bool {
        let Some(l) = self.live_mut(id) else {
            return false;
        };
        l.mood.hold(expression, seconds);
        if let Some(act) = expression.params().act {
            l.body.play(act);
        }
        true
    }

    /// Play an act: a wave, a hop, a shrug or a tilt of the head.
    pub fn play(&mut self, id: PersonId, act: Act) -> bool {
        let Some(l) = self.live_mut(id) else {
            return false;
        };
        l.body.play(act);
        true
    }

    /// Whether a person talks (their mouth cycles its open shapes).
    pub fn set_talking(&mut self, id: PersonId, talking: bool) -> bool {
        let Some(l) = self.live_mut(id) else {
            return false;
        };
        l.talking = talking;
        let clock = self.clock;
        let Some(l) = self.live_mut(id) else {
            return false;
        };
        hold_for_talk(l, talking, clock);
        true
    }

    /// Stand a person where the caller says instead of their post or path,
    /// until [`Townsfolk::release`]: `feet` a planet point (f64), `forward`
    /// a tangent there, `walking` whether they walk (a lost villager
    /// following the player). Their figure, face and circle follow.
    pub fn drive(&mut self, id: PersonId, feet: DVec3, forward: DVec3, walking: bool) -> bool {
        let Some(l) = self.live_mut(id) else {
            return false;
        };
        l.driven = Some(Placed {
            feet,
            forward,
            walking,
        });
        true
    }

    /// Rest a person on a piece of furniture (`furniture` design 7): their
    /// feet at `feet` (a seat's place on the floor, or a bed's pillow on the
    /// floor), facing `forward`, until [`Townsfolk::release`].
    pub fn rest(&mut self, id: PersonId, feet: DVec3, forward: DVec3, posture: Posture) -> bool {
        let Some(l) = self.live_mut(id) else {
            return false;
        };
        l.driven = Some(Placed {
            feet,
            forward,
            walking: false,
        });
        l.posture = Some(posture);
        l.walk = None;
        true
    }

    /// Out of a seat, still driven where they are: another player who
    /// stood up (`player-character` design 8). `false` if they were not
    /// seated.
    pub fn stand(&mut self, id: PersonId) -> bool {
        let Some(l) = self.live_mut(id) else {
            return false;
        };
        l.posture.take().is_some()
    }

    /// Whether a person rests on furniture now.
    pub fn resting(&self, id: PersonId) -> Option<Posture> {
        self.live(id).and_then(|l| l.posture)
    }

    /// Walk a person along `route` (`furniture` design 11a), from now on
    /// the town clock; at its end they rest as `end` says, or with none are
    /// released. `door` is the doorway they walk out by later.
    pub fn walk(
        &mut self,
        id: PersonId,
        route: Route,
        end: Option<(DVec3, DVec3, Posture)>,
        door: Option<Doorway>,
    ) -> bool {
        let clock = self.clock;
        let Some(l) = self.live_mut(id) else {
            return false;
        };
        l.posture = None;
        if door.is_some() {
            l.door = door;
        }
        l.walk = Some(Walk {
            route,
            from: clock,
            end,
        });
        true
    }

    /// Where a person rests, or is walking to rest: the feet of the place.
    pub fn heading_to(&self, id: PersonId) -> Option<DVec3> {
        let l = self.live(id)?;
        if let Some(w) = &l.walk {
            return w.end.map(|(feet, _, _)| feet);
        }
        l.posture.and(l.driven).map(|d| d.feet)
    }

    /// Let a resting person go (`furniture` design 11a): resting or on their
    /// way in, they walk back out by their doorway to `post`; with no
    /// doorway they are released at once. A person not resting is left.
    pub fn leave(&mut self, id: PersonId, post: DVec3) -> bool {
        let Some(l) = self.live(id) else {
            return false;
        };
        let going_in = l.walk.as_ref().is_some_and(|w| w.end.is_some());
        if l.posture.is_none() && !going_in {
            return false;
        }
        let now = l.driven.map(|d| d.feet).unwrap_or(l.placed.feet);
        match l.door {
            Some(door) => {
                let route = Route::out_through(now, door, post);
                self.walk(id, route, None, None)
            }
            None => self.release(id),
        }
    }

    /// Back to their post or path.
    pub fn release(&mut self, id: PersonId) -> bool {
        let Some(l) = self.live_mut(id) else {
            return false;
        };
        l.driven = None;
        l.posture = None;
        l.walk = None;
        l.door = None;
        true
    }

    /// How many figures are drawn now.
    pub fn drawn(&self) -> usize {
        self.slots.iter().filter(|s| s.who.is_some()).count()
    }

    /// A town of `people` standing at a planet of `radius_m`, for another
    /// module's tests (`combat`: a struck villager brings the guards).
    #[cfg(test)]
    pub(crate) fn stand_for_test(&mut self, site: u32, people: Vec<Person>, radius_m: f64) {
        let live = people
            .into_iter()
            .map(|person| {
                let placed = person.at(0.0, radius_m);
                Live {
                    mood: Mood::new(Expression::Neutral),
                    face: Face::new(1, Expression::Neutral),
                    body: Body::new(1),
                    forward: placed.forward,
                    placed,
                    driven: None,
                    posture: None,
                    walk: None,
                    door: None,
                    chosen: Chosen {
                        expression: Expression::Neutral,
                        focus: false,
                    },
                    talking: false,
                    held: None,
                    behind: 0.0,
                    centre: DVec3::ZERO,
                    person,
                }
            })
            .collect();
        self.towns.push(Folk { site, live });
    }

    /// Whether a person is driven by another part of the game now.
    pub fn driven(&self, id: PersonId) -> bool {
        self.live(id).is_some_and(|l| l.driven.is_some())
    }
}

/// A plain person at a post, for another module's tests.
#[cfg(test)]
pub(crate) fn test_person(site: u32, index: u32, at: Vec3, spear: bool) -> Person {
    Person {
        id: PersonId { site, index },
        spear,
        at,
        ..proxy_person()
    }
}

/// Hold a person for a talk, or let them go when it ends
/// (`playtest-fixes-2026-11-25` 1): where they stand now, standing, from
/// the town clock `clock`; on letting go the seconds held are added to how
/// far their round runs behind. A person a caller drives (seated, led) is
/// left to the caller.
fn hold_for_talk(l: &mut Live, talking: bool, clock: f64) {
    if talking {
        if l.held.is_none() && l.driven.is_none() {
            l.held = Some((
                Placed {
                    walking: false,
                    ..l.placed
                },
                clock,
            ));
        }
    } else if let Some((_, since)) = l.held.take() {
        l.behind += (clock - since).max(0.0);
    }
}

/// Where a person is on the town clock `clock`: where a caller drives
/// them, else held for a talk, else their own round, run `behind` the
/// town's.
fn place_of(l: &Live, clock: f64, radius: f64) -> Placed {
    l.driven
        .or(l.held.map(|(p, _)| p))
        .unwrap_or_else(|| l.person.at(clock - l.behind, radius))
}

/// Move a walking person on (`furniture` design 11a): along their route
/// by the clock, and at its end rested at the place or released.
fn step_walk(l: &mut Live, clock: f64) {
    let Some(w) = &l.walk else {
        return;
    };
    let step = w.route.at(clock - w.from);
    if step.arrived {
        match w.end {
            Some((feet, forward, posture)) => {
                l.driven = Some(Placed {
                    feet,
                    forward,
                    walking: false,
                });
                l.posture = Some(posture);
            }
            None => {
                l.driven = None;
                l.posture = None;
                l.door = None;
            }
        }
        l.walk = None;
        return;
    }
    let forward = if step.forward == DVec3::ZERO {
        l.forward
    } else {
        step.forward
    };
    l.driven = Some(Placed {
        feet: step.feet,
        forward,
        walking: true,
    });
}

/// How near a town's anchor the walker is, when it stands, for the player to
/// be in it (a save reopened there); a town approached from outside stands
/// at [`crate::towns::STAND_M`].
const IN_TOWN_M: f64 = 300.0;

/// The generator a town's people roll by (`player-character` design 11,
/// option 2): the one its `people` record fixed, or, for a town an older
/// save holds without one, decided now and stored: the world's own where the
/// player has evidently been (the home village, their edits or a house they
/// built on its ground, or standing in it), the new roll with women
/// elsewhere.
fn people_roll(world: &mut World, held: &crate::towns::Held) -> u32 {
    use pbd_core::townsfolk::{PEOPLE_RECORD, PEOPLE_SCHEMA, first_roll, people_generator};
    let world_gen = crate::planet::generator_version();
    let site = held.site.id;
    let Some(save) = world.get_resource::<crate::saves::WorldSave>() else {
        return world_gen;
    };
    if let Some(g) = people_generator(&save.records, site) {
        return g;
    }
    let home = held.site.home;
    let edited = !crate::towns::edited_cells(Some(save), &held.town).is_empty();
    // Every town has a life record; a house the player built in it is
    // their mark.
    let grown = crate::town_growth::life_of(save, site)
        .is_some_and(|l| !pbd_core::town_growth::in_player_houses(&l).is_empty());
    let radius = f64::from(crate::planet::terrain_config().radius_m);
    let here = crate::towns::viewer(world);
    let inside = here.is_some_and(|p| {
        let anchor = held.site.direction.as_dvec3() * radius;
        (p.as_dvec3().normalize_or_zero() * radius - anchor).length() < IN_TOWN_M
    });
    let known = home || edited || grown || inside;
    let generator = first_roll(world_gen, known);
    let mut save = world.resource_mut::<crate::saves::WorldSave>();
    if save
        .store(
            &pbd_core::records::Author::Creation,
            vec![pbd_core::townsfolk::people_record(site, generator)],
        )
        .is_some()
    {
        save.note_record_kinds(&[(PEOPLE_RECORD, PEOPLE_SCHEMA)]);
    }
    info!(
        "town {site}: its people roll by generator {generator} (home {home}, edited {edited}, grown {grown}, inside {inside})"
    );
    generator
}

/// A town has stood: lay its people (called from `towns::stand`).
pub fn on_stand(world: &mut World, held: &crate::towns::Held, laid: &crate::towns::Laid) {
    let site = held.site.id;
    let town = &held.town;
    let generator = people_roll(world, held);
    let Some(template) = world
        .get_resource::<crate::towns::TownAssets>()
        .and_then(|a| a.template_named(&town.template))
    else {
        return;
    };
    let mut people = people_of(town, template, &laid.chart, &laid.patch, generator);
    // Households moved into houses the player built (`town-growth` design
    // 4): each drawn at its own house, the same family every time.
    if let (Some(save), Some(sites)) = (
        world.get_resource::<crate::saves::WorldSave>(),
        world.get_resource::<crate::construction::Sites>(),
    ) {
        people.extend(crate::town_growth::residents(
            save,
            sites,
            site,
            &template.scene,
        ));
    }
    let radius = f64::from(crate::planet::terrain_config().radius_m);
    let mut folk = world.get_resource_or_insert_with(Townsfolk::default);
    let t = folk.clock;
    let live: Vec<Live> = people
        .into_iter()
        .map(|person| {
            let placed = person.at(t, radius);
            let resting = person.look.resting;
            Live {
                mood: Mood::new(resting),
                face: Face::new(person.seed, resting),
                body: Body::new(person.seed),
                forward: placed.forward,
                placed,
                driven: None,
                posture: None,
                walk: None,
                door: None,
                chosen: Chosen {
                    expression: resting,
                    focus: false,
                },
                talking: false,
                held: None,
                behind: 0.0,
                centre: DVec3::ZERO,
                person,
            }
        })
        .collect();
    let mut live = live;
    if let Some(expression) = forced_expression() {
        for l in &mut live {
            l.mood.hold(expression, f32::MAX);
        }
        info!("townsfolk: every face held {}", expression.id());
    }
    info!("{}: {} townspeople", laid.name, live.len());
    // Where to stand to see them (a capture's `--at`): the first few.
    for l in live.iter().take(4) {
        let (lat, lon) = pbd_core::geo::lat_lon(l.person.at).degrees();
        debug!(
            "{}: a {:?} at --at {lat:.6} {lon:.6}",
            laid.name, l.person.look.body
        );
    }
    folk.towns.retain(|f| f.site != site);
    folk.towns.push(Folk { site, live });
}

/// `PBD_TOWNSFOLK_EXPRESSION=<id>`, a capture instrument (decision 22):
/// every townsperson holds that expression (`happy`, `sleepy`, ...), so a
/// fixed-step capture shows a chosen face. Unset, faces follow what happens.
/// It changes nothing a player meets.
fn forced_expression() -> Option<Expression> {
    static FORCED: std::sync::OnceLock<Option<Expression>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| {
        std::env::var("PBD_TOWNSFOLK_EXPRESSION")
            .ok()
            .and_then(|v| Expression::of_id(&v))
    })
}

/// A town has gone: its people go with it, their figures faded.
pub fn on_drop(world: &mut World, site: u32) {
    if let Some(mut folk) = world.get_resource_mut::<Townsfolk>() {
        folk.towns.retain(|f| f.site != site);
    }
}

/// Every town taken down (a new world).
pub fn on_replace(world: &mut World) {
    if let Some(mut folk) = world.get_resource_mut::<Townsfolk>() {
        folk.towns.clear();
    }
    world.insert_resource(TownsfolkSolids::default());
}

// ---------------------------------------------------------------- the kit

/// The atlas: the mouth cells at its top left, the swatches under them,
/// two texels each.
const ATLAS_W: usize = 128;
/// 128 rows since `player-character` design 10: the buzz cut's hair-on-skin
/// colours took the swatches past the 64-row atlas's 768.
const ATLAS_H: usize = 128;
const SWATCH_Y: usize = 40;

/// What every figure is drawn with.
#[derive(Resource)]
struct Kit {
    /// Each colour's swatch's middle, as a UV.
    swatch: HashMap<u32, [f32; 2]>,
    solid: Handle<StandardMaterial>,
    masked: Handle<StandardMaterial>,
    /// The far face card's: the solid one with a depth bias.
    card: Handle<StandardMaterial>,
    /// The face's shared pieces.
    white: Handle<Mesh>,
    pupil: Handle<Mesh>,
    glint: Handle<Mesh>,
    lash: Handle<Mesh>,
    arc: Handle<Mesh>,
    mouths: HashMap<Mouth, Handle<Mesh>>,
}

impl Kit {
    fn uv(&self, colour: u32) -> [f32; 2] {
        self.swatch.get(&colour).copied().unwrap_or_else(|| {
            warn!("townsfolk: no swatch for {colour:06x}");
            [
                0.5 / ATLAS_W as f32,
                (SWATCH_Y as f32 + 0.5) / ATLAS_H as f32,
            ]
        })
    }

    /// A part as a mesh, each corner's UV at its colour's swatch.
    fn mesh(&self, part: &Part) -> Mesh {
        let uvs: Vec<[f32; 2]> = part.colours.iter().map(|c| self.uv(*c)).collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, part.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, part.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    }
}

/// The atlas's pixels and each swatch's UV: the mouth cells as the
/// mockup's canvas draws them, and every colour a person can wear.
pub fn atlas_pixels(colours: &[u32]) -> (Vec<u8>, HashMap<u32, [f32; 2]>) {
    let mut px = vec![0u8; ATLAS_W * ATLAS_H * 4];
    let mouths = face::mouth_atlas();
    for y in 0..face::ATLAS_H {
        for x in 0..face::ATLAS_W {
            let at = (y * ATLAS_W + x) * 4;
            px[at..at + 4].copy_from_slice(&mouths[y * face::ATLAS_W + x]);
        }
    }
    let per_row = ATLAS_W / 2;
    let mut swatch = HashMap::new();
    for (i, &c) in colours.iter().enumerate() {
        let (sx, sy) = ((i % per_row) * 2, SWATCH_Y + (i / per_row) * 2);
        assert!(
            sy + 2 <= ATLAS_H,
            "the townsfolk atlas has no room for {} swatches",
            colours.len()
        );
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let at = ((sy + dy) * ATLAS_W + sx + dx) * 4;
            px[at..at + 4].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]);
        }
        swatch.insert(
            c,
            [
                (sx as f32 + 1.0) / ATLAS_W as f32,
                (sy as f32 + 1.0) / ATLAS_H as f32,
            ],
        );
    }
    (px, swatch)
}

/// A face card (`townsfolk` 15.1 and 15.2): a baked tile drawn as one flat
/// mesh over the card's area, each run of same-coloured texels in a row one
/// quad whose corners sit on its colour's swatch, so every texel is exactly
/// its colour and nothing is drawn where the tile has none. One piece at
/// one depth, in the person's own skin, brows and blush.
fn card_mesh(kit: &Kit, tile: &[Option<u32>], px: usize) -> Mesh {
    let (w, [y0, y1]) = (face_card::CARD_W, face_card::CARD_Y);
    let (sx, sy) = (w / px as f32, (y1 - y0) / px as f32);
    let (mut positions, mut uvs) = (Vec::new(), Vec::new());
    for (j, row) in tile.chunks(px).enumerate() {
        let (top, bottom) = (y1 - j as f32 * sy, y1 - (j + 1) as f32 * sy);
        let mut i = 0;
        while i < row.len() {
            let Some(c) = row[i] else {
                i += 1;
                continue;
            };
            let start = i;
            while i < row.len() && row[i] == Some(c) {
                i += 1;
            }
            let (x0, x1) = (-w / 2.0 + start as f32 * sx, -w / 2.0 + i as f32 * sx);
            for [x, y] in [
                [x0, bottom],
                [x1, bottom],
                [x1, top],
                [x0, bottom],
                [x1, top],
                [x0, top],
            ] {
                positions.push([x, y, 0.0]);
                uvs.push(kit.uv(c));
            }
        }
    }
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// A person's ten face cards, one per expression in [`Expression::ALL`]'s
/// order, baked from each expression's resting face on their own look.
fn card_meshes(kit: &Kit, meshes: &mut Assets<Mesh>, who: &CardLook) -> Vec<Handle<Mesh>> {
    Expression::ALL
        .iter()
        .map(|e| {
            let tile = face_card::bake_tile(&face_card::resting_pose(*e), who, face_card::TILE_PX);
            meshes.add(card_mesh(kit, &tile, face_card::TILE_PX))
        })
        .collect()
}

/// Which face a person shows far off: talking shows Talking's tile, asleep
/// Sleepy's, else their expression's.
fn card_expression(chosen: Expression, talking: bool, asleep: bool) -> Expression {
    if talking {
        Expression::Talking
    } else if asleep {
        Expression::Sleepy
    } else {
        chosen
    }
}

/// Whether part `k` of [`pose_parts`] is drawn, `posed` whether its pose
/// shows it and `card` the far card's share ([`FaceLod`]): the face's
/// pieces while the card is not whole, the card while it shows at all,
/// everything else as posed.
/// Where a [`Posture::Tip`] figure's feet are and how it is turned:
/// lying (`lie` 1) as [`Posture::Lie`] lays it from `at` (the pillow) along
/// `forward`, standing (0) at `at` turned `stand`, and between, its middle
/// moved and its turn slerped, so nothing jumps.
fn tipped(
    at: DVec3,
    centre: DVec3,
    forward: DVec3,
    stand: Quat,
    height: f64,
    lie: f32,
    top_m: f32,
) -> (DVec3, Quat) {
    let up = up_of(at - centre);
    let along = (forward - up * forward.dot(up))
        .try_normalize()
        .unwrap_or(DVec3::X);
    let head = -along;
    let x = head.cross(up);
    let lay = Quat::from_mat3(&Mat3::from_cols(x.as_vec3(), head.as_vec3(), up.as_vec3()));
    let lie = lie.clamp(0.0, 1.0);
    let lying_mid = at + along * (height * 0.5 - 0.12) + up * f64::from(top_m + 0.1);
    let standing_mid = at + up * (height * 0.5);
    let mid = standing_mid.lerp(lying_mid, f64::from(lie));
    let rot = stand.slerp(lay, lie).normalize();
    let feet = mid - (rot * Vec3::Y).as_dvec3() * (height * 0.5);
    (feet, rot)
}

/// A figure's fade one frame on toward `to` (0 or 1): held there once it
/// arrives, so a whole figure is never faded (`intro-cutscene` design 44:
/// at `shown == to == 1` it was faded 2% every other frame and blinked).
fn fade_toward(shown: f32, to: f32, dt: f32) -> f32 {
    let step = dt / FADE_S;
    if to > shown {
        (shown + step).min(to)
    } else if to < shown {
        (shown - step).max(to)
    } else {
        shown
    }
}

fn part_drawn(k: usize, posed: bool, card: f32) -> bool {
    match k {
        6..=26 => posed && card < 1.0,
        CARD => card > 0.0,
        _ => posed,
    }
}

/// A quad of the atlas: a cell's pixels on a `w` x `h` quad centred at its
/// middle (the mouth) or with its top at 0 (none here).
fn cell_mesh(w: f32, h: f32, cell: Mouth) -> Mesh {
    let part = figure::quad(w, h, -h / 2.0, 0);
    let c = cell.cell();
    let (ox, oy) = ((c % 4) * face::CELL_W, (c / 4) * face::CELL_H);
    let (u0, u1) = (
        ox as f32 / ATLAS_W as f32,
        (ox + face::CELL_W) as f32 / ATLAS_W as f32,
    );
    let (v0, v1) = (
        oy as f32 / ATLAS_H as f32,
        (oy + face::CELL_H) as f32 / ATLAS_H as f32,
    );
    let uvs: Vec<[f32; 2]> = part
        .positions
        .iter()
        .map(|p| {
            [
                u0 + (p[0] / w + 0.5) * (u1 - u0),
                v1 - (p[1] / h + 0.5) * (v1 - v0),
            ]
        })
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, part.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, part.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

fn setup(
    mut commands: Commands,
    assets: Option<Res<crate::towns::TownAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let tunics: Vec<u32> = assets
        .as_deref()
        .map(|a| {
            [
                &a.village, &a.walled, &a.harbour, &a.desert, &a.tundra, &a.jungle,
            ]
            .into_iter()
            .flat_map(|t| t.people.iter().map(|p| p.tunic))
            .collect()
        })
        .unwrap_or_default();
    let colours = look::swatches(tunics);
    let (px, swatch) = atlas_pixels(&colours);
    let mut image = Image::new(
        Extent3d {
            width: ATLAS_W as u32,
            height: ATLAS_H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = bevy::image::ImageSampler::nearest();
    let atlas = images.add(image);
    let base = |alpha_mode| StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(atlas.clone()),
        perceptual_roughness: 0.9,
        reflectance: 0.2,
        alpha_mode,
        ..default()
    };
    let solid = materials.add(base(AlphaMode::Opaque));
    let masked = materials.add(base(AlphaMode::Mask(0.5)));
    let card = materials.add(StandardMaterial {
        depth_bias: CARD_DEPTH_BIAS,
        ..base(AlphaMode::Opaque)
    });
    let mut kit = Kit {
        swatch,
        solid,
        masked,
        card,
        white: Handle::default(),
        pupil: Handle::default(),
        glint: Handle::default(),
        lash: Handle::default(),
        arc: Handle::default(),
        mouths: HashMap::new(),
    };
    let (wr, pr) = (figure::WR, figure::PR);
    kit.white = meshes.add(kit.mesh(&figure::eye_white()));
    kit.pupil = meshes.add(kit.mesh(&figure::disc(pr, figure::PUPIL)));
    kit.glint = meshes.add(kit.mesh(&figure::disc(figure::GR, figure::GLINT)));
    kit.lash = meshes.add(kit.mesh(&figure::quad(2.04 * wr, 0.01, -0.005, figure::LASH)));
    kit.arc = meshes.add(cell_mesh(2.0 * wr, wr, Mouth::Happy));
    for m in Mouth::ALL {
        let [w, h] = figure::MOUTH_WH;
        kit.mouths.insert(m, meshes.add(cell_mesh(w, h, m)));
    }
    info!("townsfolk: an atlas of {} swatches", colours.len());
    commands.insert_resource(kit);
}

// ---------------------------------------------------------------- a figure

/// Each mesh entity of a figure, every one a direct child of its root.
#[derive(Clone, Copy)]
struct Parts {
    body: Entity,
    legs: [Entity; 2],
    arms: [Entity; 2],
    head: Entity,
    /// Per eye: the white with its rim, the pupil, the catch-light, the lid, the lash
    /// line and the happy arc.
    eyes: [[Entity; 6]; 2],
    brows: [Entity; 2],
    /// Per side, a blush per level.
    blush: [[Entity; 3]; 2],
    mouth: Entity,
    /// The far face card (`townsfolk` 15.2).
    card: Entity,
}

/// One drawn figure.
struct Slot {
    root: Entity,
    parts: Parts,
    figure: Figure,
    /// The look the figure was built from: a person whose look changes
    /// (the player choosing another) is built again.
    look: look::Look,
    who: Option<PersonId>,
    shown: f32,
    mouth: Mouth,
    /// Its person's face cards, in [`Expression::ALL`]'s order, and the
    /// one shown.
    cards: Vec<Handle<Mesh>>,
    card_shows: Expression,
    /// Near pieces or far card, from the first frame it is posed.
    lod: Option<FaceLod>,
}

/// A figure: its root at `at`, its parts built from `look`.
fn spawn_figure(
    commands: &mut Commands,
    kit: &Kit,
    meshes: &mut Assets<Mesh>,
    person: &Person,
    at: Transform,
    proxy: bool,
) -> (Entity, Parts, Figure, Vec<Handle<Mesh>>) {
    let mut figure = Figure::of(&person.look);
    if person.spear {
        figure.with_spear();
    }
    let root = commands
        .spawn((
            Name::new(format!(
                "Townsperson {}:{}",
                person.id.site, person.id.index
            )),
            TownPerson {
                id: person.id,
                role: person.role.clone(),
            },
            LitByField,
            LitLikeTerrain,
            Faded(if proxy { 0.0 } else { 1.0 }),
            at,
            if proxy {
                Visibility::Visible
            } else {
                Visibility::Hidden
            },
        ))
        .id();
    if proxy {
        commands.entity(root).insert(crate::loading::PrewarmProxy);
    } else if person.id.site != PLAYERS_SITE {
        // The interact key talks to them (`townsfolk` design 5 to 12).
        commands.entity(root).insert(crate::economy::Talker {
            site: person.id.site,
            index: person.id.index,
            role: person.role.clone(),
        });
    }
    let mut piece = |mesh: Handle<Mesh>, material: &Handle<StandardMaterial>| {
        commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                bevy::light::NotShadowCaster,
                Transform::default(),
                Visibility::Inherited,
                ChildOf(root),
            ))
            .id()
    };
    let mut part = |mesh: Handle<Mesh>, masked: bool| {
        piece(mesh, if masked { &kit.masked } else { &kit.solid })
    };
    let own = |meshes: &mut Assets<Mesh>, p: &Part| meshes.add(kit.mesh(p));
    let body = part(own(meshes, &figure.body), false);
    let legs = [0, 1].map(|i| part(own(meshes, &figure.legs[i]), false));
    let arms = [0, 1].map(|i| part(own(meshes, &figure.arms[i]), false));
    let head = part(own(meshes, &figure.head), false);
    let lid = own(meshes, &figure::quad(figure::LID_W, 1.0, -1.0, figure.skin));
    let brow = own(meshes, &figure::quad(0.1, 0.026, -0.013, figure.brow));
    let blushes = figure.blush.map(|c| own(meshes, &figure::disc(1.0, c)));
    let eyes = [0, 1].map(|_| {
        [
            part(kit.white.clone(), false),
            part(kit.pupil.clone(), false),
            part(kit.glint.clone(), false),
            part(lid.clone(), false),
            part(kit.lash.clone(), false),
            part(kit.arc.clone(), true),
        ]
    });
    let brows = [0, 1].map(|_| part(brow.clone(), false));
    let blush = [0, 1].map(|_| blushes.clone().map(|b| part(b, false)));
    let mouth = part(kit.mouths[&Mouth::Smile].clone(), true);
    // The far card, one mesh per expression baked from this person's own
    // look (`townsfolk` 15.1 and 15.2), hidden until it is far.
    let cards = card_meshes(kit, meshes, &CardLook::of(&person.look, &figure));
    let resting = Expression::ALL
        .iter()
        .position(|e| *e == person.look.resting)
        .unwrap_or(0);
    let card = piece(cards[resting].clone(), &kit.card);
    let parts = Parts {
        body,
        legs,
        arms,
        head,
        eyes,
        brows,
        blush,
        mouth,
        card,
    };
    for k in 6..=26 {
        commands
            .entity(parts.get(k))
            .insert(CrossFaded::Leaving(0.0));
    }
    commands
        .entity(card)
        .insert((CrossFaded::Coming(0.0), Visibility::Hidden));
    (root, parts, figure, cards)
}

/// Where each part goes this frame, in the root's space: the mockup's
/// groups composed (decisions 21 and 23).
fn pose_parts(
    f: &Figure,
    pose: &Pose,
    face: &FacePose,
    look: &look::Look,
) -> Vec<(usize, Option<Affine3A>)> {
    let t = Affine3A::from_translation;
    let g = t(Vec3::new(0.0, pose.hop, 0.0));
    let body = g
        * t(Vec3::new(pose.body_x, f.leg_len + pose.body_y, 0.0))
        * Affine3A::from_rotation_z(pose.roll)
        // A rider's lean (`player-character` design 8); 0 for everyone else.
        * Affine3A::from_rotation_x(pose.lean)
        * Affine3A::from_scale(Vec3::new(pose.scale[0], pose.scale[1], pose.scale[0]));
    let mut out = Vec::with_capacity(30);
    out.push((0, Some(body)));
    for (i, s) in [(0usize, -1.0f32), (1, 1.0)] {
        out.push((
            1 + i,
            Some(
                body * t(f.leg_at[i])
                    * Affine3A::from_rotation_x(pose.legs[i])
                    * Affine3A::from_rotation_z(s * pose.leg_spread),
            ),
        ));
    }
    for i in 0..2 {
        let [x, z] = pose.arms[i];
        let shoulder = body * t(f.arm_at[i]);
        // An aimed hand: the arm turned from hanging (-y) toward the point,
        // in the body's own space (the mockup's `aimArm`).
        let q = match pose.hands[i] {
            Some(hand) => {
                let to = shoulder
                    .inverse()
                    .transform_vector3(Vec3::from(hand) - Vec3::from(shoulder.translation));
                Quat::from_rotation_arc(Vec3::NEG_Y, to.normalize_or(Vec3::NEG_Y))
            }
            None => Quat::from_euler(EulerRot::XYZ, x, 0.0, z),
        };
        out.push((3 + i, Some(shoulder * Affine3A::from_quat(q))));
    }
    let hq = Quat::from_euler(
        EulerRot::YXZ,
        face.head_yaw,
        face.head_pitch + pose.head_nod,
        pose.head_roll + 0.26 * face.tilt,
    );
    let head = body
        * t(Vec3::new(f.head_at.x, f.head_at.y - pose.head_drop, 0.0))
        * Affine3A::from_quat(hq)
        * Affine3A::from_scale(Vec3::splat(f.head_scale));
    out.push((5, Some(head)));
    let fc = head * t(Vec3::new(0.0, 0.0, figure::HA));
    let (wr, pr) = (figure::WR, figure::PR);
    let lh = 1.83 * wr * face.lid;
    let ly = 0.913 * wr - lh + 0.0008;
    let lash_x = ((2.0 * (wr - ly.abs() / 1.732) + 0.01) / (2.04 * wr)).max(0.05);
    let es = face.eye * look.eye;
    // A woman's lash line heavier and her brow finer (`player-character`
    // design 9).
    let (lash_k, brow_k) = figure::lash_brow(look);
    for (i, s) in [(0usize, -1.0f32), (1, 1.0)] {
        let eye = fc
            * t(Vec3::new(s * look.gap, figure::EYE_Y, 0.0))
            * Affine3A::from_scale(Vec3::new(es, es, 1.0));
        let pg = eye
            * t(Vec3::new(
                face.pupil[0] * (0.98 * wr - pr * face.pup),
                face.pupil[1] * (0.846 * wr - 0.87 * pr * face.pup),
                0.003,
            ));
        let open = !face.arcs;
        let base = 6 + i * 6;
        out.push((base, open.then(|| eye * t(Vec3::new(0.0, 0.0, 0.002)))));
        out.push((
            base + 1,
            open.then(|| pg * Affine3A::from_scale(Vec3::splat(face.pup))),
        ));
        out.push((
            base + 2,
            open.then(|| pg * t(Vec3::new(-0.017, 0.018, 0.001))),
        ));
        out.push((
            base + 3,
            (open && lh > 0.003).then(|| {
                // From over the rim (design "Eyes with a rim") down to
                // where the lid's share puts its edge.
                eye * t(Vec3::new(0.0, figure::LID_TOP, 0.005))
                    * Affine3A::from_scale(Vec3::new(1.0, lh + figure::LID_TOP - 0.913 * wr, 1.0))
            }),
        ));
        out.push((
            base + 4,
            open.then(|| {
                eye * t(Vec3::new(0.0, ly, 0.006))
                    * Affine3A::from_scale(Vec3::new(lash_x, lash_k, 1.0))
            }),
        ));
        out.push((
            base + 5,
            face.arcs
                .then(|| eye * t(Vec3::new(0.0, 0.077 * wr, 0.003))),
        ));
        let by = figure::BROW_Y + face.brow_y[i] + (es - 1.0) * 0.065;
        out.push((
            18 + i,
            Some(
                fc * t(Vec3::new(s * (look.gap + 0.01), by, 0.003))
                    * Affine3A::from_rotation_z(face.brow_tilt[i])
                    * Affine3A::from_scale(Vec3::new(brow_k[0], brow_k[1], 1.0)),
            ),
        ));
        // The blush at the level nearest the face's.
        let level = (face.blush > 0.04).then(|| {
            look::BLUSH_LEVELS
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    (a.1 - face.blush)
                        .abs()
                        .total_cmp(&(b.1 - face.blush).abs())
                })
                .map_or(0, |(k, _)| k)
        });
        for k in 0..3 {
            out.push((
                20 + i * 3 + k,
                (level == Some(k)).then(|| {
                    fc * t(Vec3::new(s * 0.155, 0.178, 0.0015))
                        * Affine3A::from_scale(Vec3::new(0.052, 0.029, 1.0))
                }),
            ));
        }
    }
    out.push((
        26,
        Some(fc * t(Vec3::new(face.mouth_x, figure::MOUTH_Y, 0.002))),
    ));
    // The far card, in the head's frame so it turns and nods with it.
    out.push((
        CARD,
        Some(fc * t(Vec3::new(0.0, 0.0, face_card::CARD_PROUD_M))),
    ));
    out
}

impl Parts {
    /// The entity of part `k` in [`pose_parts`]'s numbering.
    fn get(&self, k: usize) -> Entity {
        match k {
            0 => self.body,
            1 | 2 => self.legs[k - 1],
            3 | 4 => self.arms[k - 3],
            5 => self.head,
            6..=17 => self.eyes[(k - 6) / 6][(k - 6) % 6],
            18 | 19 => self.brows[k - 18],
            20..=25 => self.blush[(k - 20) / 3][(k - 20) % 3],
            CARD => self.card,
            _ => self.mouth,
        }
    }
}

/// The frame at a person's feet: x across, y up, z the way they face.
fn basis(feet: DVec3, forward: DVec3) -> Quat {
    let up = up_of(feet);
    let f = (forward - up * forward.dot(up))
        .try_normalize()
        .unwrap_or_else(|| {
            let side = if up.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
            (side - up * side.dot(up)).normalize()
        });
    let x = up.cross(f);
    Quat::from_mat3(&Mat3::from_cols(x.as_vec3(), up.as_vec3(), f.as_vec3()))
}

/// Up at a planet point (f64, the planet's frame).
fn up_of(planet: DVec3) -> DVec3 {
    planet.normalize_or(DVec3::Y)
}

/// Turn `from` toward `to` about `up` by the share `k`.
fn turn_toward(from: DVec3, to: DVec3, up: DVec3, k: f64) -> DVec3 {
    let a = from.cross(to).dot(up).atan2(from.dot(to));
    (DQuat::from_axis_angle(up, a * k) * from).normalize()
}

// ---------------------------------------------------------------- each frame

/// A field-lit figure is a pipeline of its own: one shown behind the
/// loading screen, tiny, in front of the eye, so its two materials are
/// built before `READY` (`loading` decision 6).
fn prewarm(
    mut commands: Commands,
    kit: Option<Res<Kit>>,
    warming: Res<crate::loading::Warming>,
    mut meshes: ResMut<Assets<Mesh>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut done: Local<bool>,
) {
    if *done || warming.immediate() {
        return;
    }
    let Some(kit) = kit else {
        return;
    };
    let Some(eye) = cameras
        .iter()
        .find(|(camera, _)| camera.is_active)
        .map(|(_, at)| at.translation() + at.forward() * 2.0)
    else {
        return;
    };
    let person = proxy_person();
    let at = Transform::from_translation(eye).with_scale(Vec3::splat(1e-4));
    let (_, parts, _, _) = spawn_figure(&mut commands, &kit, &mut meshes, &person, at, true);
    // Every piece shown, the arcs, blush and far card too, so all three
    // materials draw.
    for e in parts
        .eyes
        .iter()
        .flatten()
        .chain(parts.blush.iter().flatten())
        .chain(std::iter::once(&parts.card))
    {
        commands.entity(*e).insert(Visibility::Inherited);
    }
    *done = true;
}

fn proxy_person() -> Person {
    use pbd_core::townsfolk::Activity;
    Person {
        id: PersonId { site: 0, index: 0 },
        role: String::new(),
        spear: true,
        at: Vec3::Y,
        altitude_m: 0.0,
        facing: Vec3::Z,
        activity: Activity::Post { work: Work::Idle },
        look: look::generate(look::FIELDS, 1, 0, look::FIELDS.cloth[0]),
        seed: 1,
    }
}

/// Every standing town's people placed, their circles given to the walker,
/// the nearest drawn, and each drawn figure posed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn step(
    mut commands: Commands,
    folk: Option<ResMut<Townsfolk>>,
    mut solids: ResMut<TownsfolkSolids>,
    kit: Option<Res<Kit>>,
    frame: Res<PlanetRenderFrame>,
    sun: Option<Res<crate::sky::Sun>>,
    time: Res<Time>,
    cameras: Query<
        (&Camera, &GlobalTransform),
        Or<(
            With<crate::walking::WalkingCamera>,
            With<crate::vehicles::VehicleCamera>,
        )>,
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    mut transforms: Query<&mut Transform>,
    mut visibility: Query<&mut Visibility>,
    mut faded: Query<&mut Faded>,
    mut mesh3d: Query<&mut Mesh3d>,
    mut crossed: Query<&mut CrossFaded>,
) {
    let (Some(mut folk), Some(kit)) = (folk, kit) else {
        return;
    };
    let folk = &mut *folk;
    let dt = time.delta_secs().min(0.1);
    folk.clock += f64::from(dt);
    let radius = f64::from(crate::planet::terrain_config().radius_m);
    let o = crate::sim_origin::from_render_frame(&frame);
    let eye = cameras
        .iter()
        .filter(|(c, _)| c.is_active)
        .max_by_key(|(c, _)| c.order)
        .map(|(_, at)| {
            o.to_world(crate::sim_origin::local_from_render(
                &frame,
                at.translation(),
            ))
            .pos
        });
    // Everyone placed, and their circles for the walker.
    solids.0.clear();
    let k_turn = 1.0 - (-f64::from(dt) / TURN_S).exp();
    for town in &mut folk.towns {
        for l in &mut town.live {
            step_walk(l, folk.clock);
            l.placed = place_of(l, folk.clock, radius);
            let up = up_of(l.placed.feet - l.centre);
            // Held for a talk: turned to the player.
            if l.held.is_some()
                && let Some(e) = eye
            {
                let to = e - l.placed.feet;
                let flat = to - up * to.dot(up);
                if flat.length() > 1e-3 {
                    l.placed.forward = flat.normalize();
                }
            }
            l.forward = turn_toward(l.forward, l.placed.forward, up, k_turn);
            solids.0.push(l.placed.feet);
            // The mood for everyone: a meeting is not missed off screen.
            let player_m = eye.map(|e| (e - l.placed.feet).length() as f32);
            let seen = Seen {
                player_m: player_m.filter(|d| *d < 2.0 * face::PART_M),
                night: sun
                    .as_deref()
                    .is_some_and(|s| s.clock.daylight(up.as_vec3()) < 0.12),
                hammering: l.person.work() == Some(Work::Hammer),
            };
            let was = l.chosen.expression;
            l.chosen = l.mood.step(dt, seen);
            if l.chosen.expression != was
                && let Some(act) = l.chosen.expression.params().act
                && act != Act::Tilt
            {
                l.body.play(act);
            }
        }
    }
    // Which are drawn: the nearest within reach.
    let Some(eye) = eye else {
        return;
    };
    folk.near.clear();
    for (t, town) in folk.towns.iter().enumerate() {
        for (i, l) in town.live.iter().enumerate() {
            let d = (l.placed.feet - eye).length() as f32;
            if d < DRAW_M {
                folk.near.push((d, t, i));
            }
        }
    }
    folk.near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    folk.near.truncate(MAX_DRAWN);
    let wanted: Vec<PersonId> = folk
        .near
        .iter()
        .map(|&(_, t, i)| folk.towns[t].live[i].person.id)
        .collect();
    let Townsfolk { towns, slots, .. } = &mut *folk;
    for slot in slots.iter_mut() {
        let Some(id) = slot.who else { continue };
        if !wanted.contains(&id) {
            slot.who = None;
            continue;
        }
        // Its look changed: taken down at once and built again below.
        let now = towns
            .iter()
            .flat_map(|t| t.live.iter())
            .find(|l| l.person.id == id)
            .map(|l| l.person.look);
        if now.is_some_and(|look| look != slot.look) {
            slot.who = None;
            slot.shown = 0.0;
        }
    }
    for id in &wanted {
        if folk.slots.iter().any(|s| s.who == Some(*id)) {
            continue;
        }
        // A figure is built for its person: a free slot that has faded out
        // is taken down and built again, or a new one made.
        let free = folk
            .slots
            .iter()
            .position(|s| s.who.is_none() && s.shown <= 0.0);
        if free.is_none() && folk.slots.len() >= MAX_DRAWN {
            continue;
        }
        let Some(l) = folk.live(*id) else { continue };
        let (root, parts, figure, cards) = spawn_figure(
            &mut commands,
            &kit,
            &mut meshes,
            &l.person,
            Transform::default(),
            false,
        );
        let slot = Slot {
            root,
            parts,
            figure,
            look: l.person.look,
            who: Some(*id),
            shown: 0.0,
            mouth: Mouth::Smile,
            card_shows: l.person.look.resting,
            cards,
            lod: None,
        };
        match free {
            Some(f) => {
                let old = std::mem::replace(&mut folk.slots[f], slot);
                commands.entity(old.root).despawn();
            }
            None => folk.slots.push(slot),
        }
    }
    // Each figure faded, posed and placed.
    let Townsfolk {
        towns,
        slots,
        instant,
        ..
    } = folk;
    for slot in slots.iter_mut() {
        if let Some(id) = slot.who
            && let Some(k) = instant.iter().position(|i| *i == id)
        {
            slot.shown = 1.0;
            instant.swap_remove(k);
        }
        let live = slot.who.and_then(|id| {
            towns
                .iter_mut()
                .find(|t| t.site == id.site)?
                .live
                .iter_mut()
                .find(|l| l.person.id == id)
        });
        let to = if live.is_some() { 1.0 } else { 0.0 };
        slot.shown = fade_toward(slot.shown, to, dt);
        if let Ok(mut v) = visibility.get_mut(slot.root) {
            let want = if slot.shown > 0.0 {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if *v != want {
                *v = want;
            }
        }
        if let Ok(mut f) = faded.get_mut(slot.root) {
            let fade = 1.0 - slot.shown;
            if f.0 != fade {
                f.0 = fade;
            }
        }
        let Some(l) = live else {
            continue;
        };
        let up = up_of(l.placed.feet - l.centre);
        let rot = basis(l.placed.feet - l.centre, l.forward);
        // The player's eye as yaw and pitch from the body's forward, while
        // they are met.
        let head = l.placed.feet
            + up * f64::from(
                slot.figure.leg_len
                    + slot.figure.head_at.y
                    + figure::EYE_Y * slot.figure.head_scale,
            );
        let to_eye = eye - head;
        let near = to_eye.length() < f64::from(face::MEET_M);
        let look_at = near.then(|| {
            let v = rot.inverse() * to_eye.as_vec3();
            [
                v.x.atan2(v.z.max(0.05)),
                v.y.atan2(Vec2::new(v.x, v.z).length()),
            ]
        });
        // Lying in a bed is asleep, unless they are being talked to.
        let asleep = matches!(l.posture, Some(Posture::Lie { .. })) && !l.talking;
        l.face.set_asleep(asleep);
        // Near pieces or far card (`townsfolk` 15.3), by the eye's distance
        // from the face.
        let eye_m = to_eye.length() as f32;
        let card = slot
            .lod
            .get_or_insert_with(|| FaceLod::new(eye_m))
            .step(dt, eye_m);
        let face_pose = l.face.step(dt, l.chosen, look_at, l.talking);
        let doing = match l.posture {
            Some(Posture::Sit { seat_m }) => {
                Doing::Sitting((slot.figure.leg_len - seat_m).max(0.0))
            }
            // The hips on the seat, where they are driven.
            Some(Posture::Ride(_)) => Doing::Sitting(slot.figure.leg_len),
            Some(Posture::Lie { .. } | Posture::Tip { .. }) => Doing::Lying,
            None if l.placed.walking => Doing::Walking(l.person.pace().unwrap_or(1.0)),
            None => match l.person.work() {
                Some(Work::Hammer) => Doing::Hammering,
                Some(Work::Wipe) => Doing::Wiping,
                _ => Doing::Standing,
            },
        };
        let mut pose = l.body.step(dt, doing, face_pose.tilt);
        if let Some(Posture::Ride(ride)) = l.posture {
            pose.legs = ride.legs;
            pose.leg_spread = ride.spread;
            pose.lean = ride.lean;
            pose.roll = 0.0;
            // The hands are given from the hips; the figure's space is from
            // its feet, and the hips are on the seat a leg's length down.
            pose.hands = ride.hands.map(|h| {
                h.map(|h| (h + Vec3::new(0.0, pose.body_y + slot.figure.leg_len, 0.0)).to_array())
            });
        }
        // Lying: the figure laid on its back along the bed, its head on the
        // pillow where it is driven, its feet toward the bed's foot.
        let (feet, rot) = match l.posture {
            Some(Posture::Lie { top_m }) => {
                let up = up_of(l.placed.feet - l.centre);
                let along = (l.placed.forward - up * l.placed.forward.dot(up))
                    .try_normalize()
                    .unwrap_or(DVec3::X);
                let head = -along;
                let x = head.cross(up);
                let lay =
                    Quat::from_mat3(&Mat3::from_cols(x.as_vec3(), head.as_vec3(), up.as_vec3()));
                let height = f64::from(slot.figure.height_m());
                let feet = l.placed.feet + along * (height - 0.12) + up * f64::from(top_m + 0.1);
                (feet, lay)
            }
            Some(Posture::Tip { lie, top_m }) => {
                let height = f64::from(slot.figure.height_m());
                tipped(
                    l.placed.feet,
                    l.centre,
                    l.placed.forward,
                    rot,
                    height,
                    lie,
                    top_m,
                )
            }
            _ => (l.placed.feet, rot),
        };
        let local = o.to_local(WorldPos::new(o.frame, feet));
        if let Ok(mut t) = transforms.get_mut(slot.root) {
            t.translation = crate::render_origin::render_from_physics(&frame, local);
            t.rotation = rot;
            t.scale = Vec3::ONE;
        }
        for (k, at) in pose_parts(&slot.figure, &pose, &face_pose, &l.person.look) {
            let e = slot.parts.get(k);
            if let Ok(mut c) = crossed.get_mut(e) {
                let want = if k == CARD {
                    CrossFaded::Coming(card)
                } else {
                    CrossFaded::Leaving(card)
                };
                if *c != want {
                    *c = want;
                }
            }
            if let Ok(mut v) = visibility.get_mut(e) {
                let want = if part_drawn(k, at.is_some(), card) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *v != want {
                    *v = want;
                }
            }
            if let Some(at) = at
                && let Ok(mut t) = transforms.get_mut(e)
            {
                *t = Transform::from_matrix(Mat4::from(at));
            }
        }
        if face_pose.mouth != slot.mouth
            && let Ok(mut m) = mesh3d.get_mut(slot.parts.mouth)
        {
            m.0 = kit.mouths[&face_pose.mouth].clone();
            slot.mouth = face_pose.mouth;
        }
        let shows = card_expression(l.chosen.expression, l.talking, asleep);
        if shows != slot.card_shows
            && let Some(i) = Expression::ALL.iter().position(|e| *e == shows)
            && let Ok(mut m) = mesh3d.get_mut(slot.parts.card)
        {
            m.0 = slot.cards[i].clone();
            slot.card_shows = shows;
        }
    }
}

/// Where the figures are posed each frame: anything that drives a figure
/// this frame runs before it (`vehicles::rider`).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FolkPosed;

/// The townspeople.
pub struct TownsfolkPlugin;

impl Plugin for TownsfolkPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Townsfolk>()
            .init_resource::<TownsfolkSolids>()
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    prewarm.run_if(resource_exists::<crate::loading::Warming>),
                    step.after(crate::towns::stand_in_range).in_set(FolkPosed),
                ),
            );
    }
}
