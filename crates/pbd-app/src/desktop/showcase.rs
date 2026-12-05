//! `--showcase <name>` (`step-videos` 2.1, 2.2, 5.1, 5.4): a bot plays the
//! game toward the goal a shot list states, through the player's own input
//! path, in real time, so OBS can film it.
//!
//! What "the player's own input path" means here, concretely:
//! - keys and mouse buttons are pressed and released in Bevy's
//!   `ButtonInput`, in `PreUpdate` after the input systems and before any
//!   reader, which is where the physical keyboard's presses land;
//! - the look moves by the mouse's motion (`AccumulatedMouseMotion`), at a
//!   turn rate a hand would make, so the walker's own mouse-look turns it;
//! - the hotbar is picked with its number keys, the tool with G held and
//!   the wheel, a panel opened with its key (I, F, O) and shut with it;
//! - a panel's button is pressed as the pointer presses it: its
//!   `Interaction` goes to `Pressed` after the UI's focus pass, which is what
//!   the button's own handler reads.
//!
//! Nothing here sets an item, a count, a mission or a world state. The bot
//! reads the screen's state (what is aimed, what is carried, where the
//! animals are, the float's phase) the way a player looks at the screen.
//!
//! It prints `SHOWCASE_START <name>`, `SHOT <n> <caption>` at each shot,
//! and `SHOWCASE_END <name>` when its goal is met, then quits. A shot that
//! cannot finish fails the run: `SHOWCASE_STALL` and no `SHOWCASE_END`.
//!
//! locale: dev

mod build;
pub mod control;
pub mod file;
pub mod path;
pub mod think;

use super::digging::{self, Aim};
use super::menu::Screen;
use avian3d::prelude::Position;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use file::{Act, Showcase, Until};
use pbd_app::planet::{PlanetContact, PlanetFine, planet_radius, surface_height};
use pbd_app::saves::WorldSave;
use pbd_app::ui_kit::Localized;
use pbd_core::inventory::{CARRIED, Item, SLOTS, Tool};
use pbd_core::terrain::Material;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// The radians one pixel of mouse motion turns the look: the walker's own.
const PER_PIXEL: f32 = pbd_app::flight_view::MOUSE_LOOK_SENSITIVITY;
/// The fastest the bot turns, radians a second: a quick hand, not a snap.
const TURN_RATE: f32 = 2.6;
/// How close an aim has to be, radians.
const AIMED: f32 = 0.035;

/// The showcase being played, and the bot playing it.
#[derive(Resource)]
pub struct Player {
    pub name: String,
    pub file: Showcase,
    pub stills: Option<PathBuf>,
    bot: Bot,
}

impl Player {
    pub fn new(name: String, file: Showcase, stills: Option<PathBuf>) -> Self {
        Self {
            name,
            file,
            stills,
            bot: Bot::default(),
        }
    }

    /// The shot being played, counted from 1 (`play-frame-budget`'s
    /// frame-log column).
    pub fn shot(&self) -> usize {
        self.bot.shot + 1
    }

    /// Start at shot `n`, counted from 1.
    pub fn starting_at(mut self, n: usize) -> Self {
        self.bot.shot = n.saturating_sub(1);
        self
    }
}

/// What the game said happened, counted, so the bot knows a deed took (the
/// same messages the missions count).
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tally {
    dug: u32,
    placed: u32,
    cast: u32,
    caught: u32,
    tilled: u32,
    planted: u32,
    picked: u32,
    harvested: u32,
    collected: u32,
    tamed: u32,
    penned: u32,
    cooked: u32,
    ate: u32,
    gathered: u32,
}

/// The caption bar's text (`step-videos` 2.2).
#[derive(Component)]
pub struct CaptionText;

/// A panel control to press this frame, after the UI's focus pass.
#[derive(Clone, Debug, PartialEq)]
enum Click {
    /// A row of the pack's recipe list, by the hands' recipe index.
    Recipe(usize),
    CraftHand,
    Well(usize),
    CraftBench,
    Cook(String),
    Smelt(String),
    Cell(usize),
    /// A mission tree card, by its mission index.
    Card(usize),
    /// A map legend's row: a raster layer by its index in `MapLayers`.
    MapLayer(usize),
    /// Nothing: every control's press left standing is let go, so a click
    /// off the panels lands on the background (a stack held is dropped).
    Clear,
    /// A button of the talk, trade or board panel.
    Talk(super::talk::TalkAction),
    /// The open container's coins.
    Coins,
    /// A path picker's card, by its branch (`survival-mode` 6.5).
    Path(String),
    /// The Missions screen's Paths plaque, which opens the picker.
    Paths,
    /// The workbench's REPAIR plaque (`survival-mode` design 11).
    Repair,
    /// A button of the bedroll's hours picker (`survival-mode`, A night's
    /// sleep).
    Sleep(super::survival_places::SleepButton),
    /// A button of the pump house's panel (`vehicle-yards` design 11).
    Dock(super::dock::DockButton),
    /// A control of the ship builder (`vehicle-yards` 11.5).
    Builder(super::ship_builder::BuilderButton),
}

/// One frame's inputs.
#[derive(Default)]
struct Intent {
    held: HashSet<KeyCode>,
    taps: Vec<KeyCode>,
    lmb: bool,
    /// The button a held `lmb` presses in play: the one for the hand that
    /// holds what is being used (`work_right`). UI clicks stay on the left.
    work_right: bool,
    /// The stroke is a strike with the weapon on the hotbar, not a tool's.
    strike: bool,
    lmb_tap: bool,
    rmb_tap: bool,
    look: Vec2,
    wheel: i32,
    click: Option<Click>,
    /// The pointer moved to this place in the window, logical pixels, as a
    /// player's hand moves the mouse over an open screen.
    pointer: Option<Vec2>,
}

/// What an act says after a frame.
enum Status {
    Running,
    Done,
    Fail(String),
}

/// Digging through what holds the walker up: the tool it had to put back,
/// the tool it is fetching (G and the wheel), and how long it has been at it.
#[derive(Clone, Copy, Debug)]
struct Through {
    was: Option<Tool>,
    fetching: Option<Option<Tool>>,
    fetch_s: f32,
    since: f32,
    block_s: f32,
}

/// A station farther than this is made again where the bot stands, m.
const STATION_NEAR_M: f32 = 25.0;

/// A plan being walked (`bot-path-planner` design 3).
struct PlanRun {
    plan: path::Plan,
    goal: Vec3,
    made: f32,
    step_since: f32,
    dig_since: f32,
    /// The tool in hand before the first dig, put back on arrival.
    was: Option<Tool>,
}

/// The live ground as the planner reads it: finest cells by index, blocks
/// by the fine set and the save's edits, a standing tree's trunk a block
/// never dug, unloaded ground never entered.
struct LiveGround<'a, 'b> {
    s: &'a Sight<'b>,
    axe_logs: u16,
    cache: std::cell::RefCell<HashMap<(usize, usize), path::Block>>,
    /// Cells the walker was held short of for this goal: never entered.
    avoid: &'a [usize],
}

impl path::Ground for LiveGround<'_, '_> {
    fn neighbours(&self, cell: usize) -> Vec<usize> {
        let records = self.s.fine.set.finest_records();
        let Some(r) = records.get(cell) else {
            return Vec::new();
        };
        self.s.fine.set.finest_neighbors[cell][..r.degree()]
            .iter()
            .map(|&n| n as usize)
            .collect()
    }

    fn centre(&self, cell: usize) -> Vec3 {
        let r = &self.s.fine.set.finest_records()[cell];
        Vec3::from_slice(&r.direction_height[..3]).normalize()
    }

    fn block(&self, cell: usize, layer: usize) -> path::Block {
        if self.avoid.contains(&cell) {
            return path::Block::Never;
        }
        if let Some(b) = self.cache.borrow().get(&(cell, layer)) {
            return *b;
        }
        let key = self.s.fine.set.finest_records()[cell].key();
        // The column by its record index (no search by key per block).
        let _ = key;
        let material = match self.s.fine.set.columns.column(cell) {
            Some(column) => Some(column.material(layer)),
            None => self
                .s
                .fine
                .set
                .adoptable(cell, &self.s.save.edits)
                .map(|column| column.material(layer)),
        };
        let b = match material {
            None => path::Block::Never,
            // The sea is not in the columns: open air under its level is the
            // sea, so nothing is dug or walked under it.
            Some(Material::Air)
                if pbd_core::column::layer_altitude(layer) + 0.5 < 0.0
                    && surface_height(path::Ground::centre(self, cell)) < 0.0 =>
            {
                path::Block::Water
            }
            Some(Material::Air) => {
                // A standing tree's trunk over its ground block.
                // Only the open block just over a cell's ground can hold a
                // trunk; the tree test searches the set, so it is asked
                // only there.
                if layer > 0
                    && path::Ground::block(self, cell, layer - 1).solid()
                    && digging::under_standing_tree(
                        self.s.fine,
                        self.s.save,
                        self.axe_logs,
                        (key, layer - 1),
                    )
                {
                    path::Block::Never
                } else {
                    path::Block::Open
                }
            }
            Some(m) if m.is_water() => path::Block::Water,
            Some(m) if m.is_lamp() || pbd_core::station::station_of(m).is_some() => {
                path::Block::Never
            }
            // A field's tilled soil is walked on, never dug through: under
            // a crop, digging it uproots the crop (2026-11-22: the first
            // chili sown, uprooted three seconds later by the walk on).
            Some(Material::Tilled) => path::Block::Never,
            // A standing tree's own ground is not dug until it is felled.
            Some(_)
                if digging::under_standing_tree(
                    self.s.fine,
                    self.s.save,
                    self.axe_logs,
                    (key, layer),
                ) =>
            {
                path::Block::Never
            }
            Some(m) => path::Block::Dig(dig_cost(m)),
        };
        self.cache.borrow_mut().insert((cell, layer), b);
        b
    }
}

/// What digging a block costs the planner, metres of walking: earth is
/// quick with the shovel, stone slow with the pickaxe. Dear enough that a
/// walk round beats a tunnel unless the way round is much longer (seen
/// 2026-11-20: at 2 and 4 the bot tunnelled after a hen, 20 digs a plan,
/// and never tamed her).
fn dig_cost(m: Material) -> f32 {
    // Doubled (2026-11-21): on a 200 m walk to a herd the bot still cut a
    // trench through a hill, met rock and sank into a stone slot.
    6.0 * match m {
        Material::Soil
        | Material::Grass
        | Material::Dirt
        | Material::Sand
        | Material::DryGrass
        | Material::JungleGrass
        | Material::Snow
        | Material::Tilled
        | Material::DesertSand => 2.0,
        Material::Stone | Material::Rock | Material::Ore | Material::Basalt => 3.3,
        _ => 2.5,
    }
}

/// What a bot is walking to or working on.
#[derive(Clone, Copy, Debug)]
enum Goal {
    Cell(u32),
    Tree(u32),
    Point(Vec3, Vec3),
}

#[derive(Default)]
struct Bot {
    /// Townsfolk talked to in this run, by site and index (`Talk`).
    talked: HashSet<(u32, u32)>,
    /// The townsperson F was just pressed at, until the talk opens.
    talking_to: Option<(u32, u32)>,
    /// A town sought once for want of townsfolk (`Talk`).
    sought_town: bool,
    /// Townsfolk asked who did not offer TRADE (`Trade`).
    not_trader: HashSet<(u32, u32)>,
    /// Townsfolk asked who did not offer WORK (`Job`).
    not_giver: HashSet<(u32, u32)>,
    /// Towns moved on to for want of a job giver in reach (`Job`).
    job_towns: u8,
    /// Jobs taken and given back as not the bot's kind (`Job`).
    skipped_jobs: HashSet<u64>,
    /// The job whose work was last set going, and how many times.
    job_worked: Option<(u64, u32)>,
    /// Pieces F was pressed at that did not take the bot (`Furniture`).
    pieces_passed: HashSet<u64>,
    /// The piece F was last pressed at, until it takes the bot.
    piece_pressed: Option<u64>,
    started: Option<f32>,
    ended: Option<f32>,
    failed: bool,
    shot: usize,
    act: usize,
    shot_s: f32,
    act_s: f32,
    phase: u32,
    phase_s: f32,
    count: u32,
    tries: u32,
    /// Times a station's F aim missed it this act (`station`): each miss
    /// tries the next way in (another point, backing off, climbing out).
    station_misses: u32,
    /// When `spare_stations` last logged a spared dig.
    spare_logged: f32,
    mark: Tally,
    goal: Option<Goal>,
    used: HashSet<u32>,
    gave_up: HashSet<u32>,
    field: Vec<u32>,
    pen_centre: Option<Vec3>,
    pen_edges: Vec<(Vec3, Vec3)>,
    pieces: usize,
    sel: (u32, f32),
    /// Making room (`drop-and-trash` design 4): the step and its clock.
    room: (u32, f32),
    /// A `Store` act under way: one junk stack into the chest, pack or no
    /// pack full (`starter-missions`, "A chest").
    store_now: bool,
    sel_from: usize,
    walk_anchor: Option<(Vec3, f32)>,
    /// The watchdog: the goal walked to, the nearest it came, and when.
    nearest: Option<(Vec3, f32, f32)>,
    detour_s: f32,
    roam_to: Option<Vec3>,
    climb_s: f32,
    /// Where an `Away` began, and the point it walks to next.
    away_from: Option<Vec3>,
    away_to: Option<Vec3>,
    /// The place `Mark` and `MapGoal` put the map's mark on.
    mark_goal: Option<Vec3>,
    /// `MapGoal`: the zoom at the last turn of the wheel, and the turns.
    map_zoom: (f32, u32),
    /// `Swim`: the swim under way.
    swim: Option<SwimRun>,
    /// The piece of clutter `PickUp` is going for: its cell's key, kind and
    /// middle.
    clutter_goal: Option<(u32, pbd_core::scatter::Kind, Vec3)>,
    /// Pieces it gave up on, by cell key and kind.
    clutter_gave_up: HashSet<(u32, pbd_core::scatter::Kind)>,
    /// Where the bot last got stuck, and until when it builds itself up.
    stuck_at: Option<Vec3>,
    climb_until: f32,
    /// Set by an act that must not dig its way along (the hunt): the walk
    /// digs only when the bot is trapped.
    no_dig: bool,
    /// The act now is a `Dig` or a `Mine`, which may dig under water.
    dig_act: bool,
    /// Animals given up on this hunt (where they were): out of reach.
    hunt_skip: Vec<Vec3>,
    /// The hunt's target: where it was, the nearest the bot got, and since.
    hunt_best: Option<(Vec3, f32, f32)>,
    /// Seconds spent climbing toward the hunt's present target: past
    /// `HUNT_CLIMB_MAX_S` it is out of reach (night run: under a quarry on
    /// a ledge, its distance across the ground falling as it wandered, so
    /// the loop guard never fired).
    hunt_climb_s: f32,
    /// The hunt's climb out: the altitude it started from and when, so a
    /// climb that gains nothing hands over to the unstick (day pass
    /// 2026-12-01: 6 m under a quarry for 90 s, the build refused).
    hunt_climb_from: Option<(f32, f32)>,
    /// The walk back to the fire: the nearest it has been, and when.
    fire_follow: Option<(f32, f32)>,
    /// The fire whose walk back was given up: a new one is made instead.
    fire_follow_gave_up: Option<u32>,
    /// The progress watchdog: where the bot stood, the missions' and the
    /// pack's state then, and when; nothing moving for long is a stall.
    progress: Option<(Vec3, u64, f32)>,
    fail_frames: u32,
    /// Where the bot started: what it roams round before it has a bench.
    home: Option<Vec3>,
    /// The chest it is storing junk in (`storage-chests` design 6).
    room_chest: Option<(u32, usize, Vec3)>,
    /// The stack it picked up to store.
    room_item: Option<Item>,
    /// The pack slot a junk stack was swapped out of.
    room_from: usize,
    /// Swaps of a junk stack onto the hotbar tried in this clearing: past
    /// two, the stack is dropped from the pack itself (run 5: the swap
    /// looped for minutes with the hotbar all kit and tools).
    room_swaps: u32,
    /// The climate a seek went for: fresh ground is dug and tilled only
    /// where the game's own rule gives it (`mission-playthrough` 5.3).
    climate: Option<pbd_core::farming::Climate>,
    /// Until when a long walk leaves the surface route for the planner (it
    /// was held on the surface).
    surface_off_until: f32,
    roam_s: f32,
    /// The first cast's water and stand, for casting round it.
    fish_from: Option<(Vec3, Vec3)>,
    /// The tops of the cells the bot dug holes in, to walk round.
    holes: Vec<Vec3>,
    look_goal: Option<(Vec3, f32, f32)>,
    index: Option<(u64, HashMap<u32, usize>)>,
    released: Vec<KeyCode>,
    lmb_down: bool,
    /// The walk being followed (`bot-path-planner`).
    plan: Option<PlanRun>,
    /// Cells the walker could not get into on the way to `plan_avoid_for`
    /// (an invisible wall: the collision and the blocks disagreeing).
    plan_avoid: Vec<usize>,
    /// Going up and out of a hole (`bot-path-planner` design 5.1): until the
    /// sky is open over the head.
    climbing_out: bool,
    /// The never-dug block last found over the head on a climb out, logged
    /// once.
    never_over: Option<(u32, usize)>,
    /// Up to this altitude, m, when the watchdog sends it up: the goal's
    /// height, so a pit under a tree on its rim is climbed out of too.
    climb_to: Option<f32>,
    climb_out_s: f32,
    /// Climbs out given up since the last that reached open sky: each
    /// picks another way out (2026-11-29: the same plan into the same wall
    /// for 6.5 minutes).
    climb_fails: u32,
    /// Deaths seen this run; a `Dive` ends at the first after it began.
    deaths: u32,
    /// The deaths when the running `Dive` began (not reset with the act:
    /// the revive runs between).
    dive_from: Option<u32>,
    /// How many times a dive begun out of deep water was sent to the sea
    /// first (run 9: the dive resumed from a checkpoint stood on land).
    dive_outs: u8,
    /// Where the running `SwimOut` began.
    swim_from: Option<Vec3>,
    /// The feet's altitude when a `Pillar` began, and the way a `Leap`
    /// runs, held for the act.
    pillar_from: Option<f32>,
    leap_way: Option<Vec3>,
    /// The deep water `DeepShore` stood beside, for `StepOff("water")`.
    deep_water: Option<Vec3>,
    /// A `StepOff`'s fall (run 11): the feet's altitude at the start, the
    /// lowest since, and the act's time it was last lower.
    step_fall: Option<(f32, f32, f32)>,
    swim_way: Option<Vec3>,
    /// A swim out's way so far: the place last a metre on, when, and the
    /// metres swum (run 9: the swim ran aground on a far bank and held W
    /// against it, the mission's 100 m never swum).
    swim_last: Option<(Vec3, f32)>,
    swim_path: f32,
    /// Seconds the hunt has seen a panel up, not play.
    off_play_s: f32,
    /// Walking away from a pit given up on: this way, until then.
    pit_leave: Option<(Vec3, f32)>,
    plan_avoid_for: Option<Vec3>,
    rmb_down: bool,
    tap_lmb_down: bool,
    still: u32,
    line_was_out: bool,
    bite_s: f32,
    /// `Fish`: how long to hold the cast, s, chosen so the float lands on
    /// water; and how many bearings it has tried from this stand.
    cast_hold: f32,
    cast_turns: u32,
    /// `Dig` for bait: only earth the game calls by the water.
    want_wet: bool,
    /// `Fresh`: the shore sought is a river's or a lake's, not the sea's,
    /// for this act and the `Fish` after it, until a `Shore`.
    fresh: bool,
    /// Live control (`bot-control`): paused, presses nothing; acts queued
    /// by `do`, run before the shot's own.
    paused: bool,
    /// The player has the controls (`bot-control` design 4, Ctrl+Shift+F):
    /// the bot reads nothing and presses nothing, not even key-ups, until
    /// the same keys give it back, when it starts its act over from where
    /// the player left it.
    taken: bool,
    /// The player's own Ctrl and Shift, read from the keyboard's events: the
    /// bot presses and releases Left Shift in the game's input every frame
    /// (it sprints), which wiped out a player's held Shift, so Ctrl+Shift+F
    /// never reached it.
    real_ctrl: bool,
    real_shift: bool,
    injected: std::collections::VecDeque<file::Act>,
    /// The shot file's last change seen, and when it was last looked at:
    /// an edit is played at once (`bot-control` hot reload).
    file_seen: Option<std::time::SystemTime>,
    file_checked: f32,
    /// Seconds the feet have made no headway while walking.
    stuck_s: f32,
    /// A tool being fetched by G and the wheel, and for how long.
    fetching: Option<(Option<Tool>, f32)>,
    /// Digging its way through, when stuck too long (owner, 2026-11-19:
    /// "point towards where you want to go, and equip the right tool, shovel
    /// or pick axe to mine your way").
    through: Option<Through>,
    /// `Mine`: the heading the stair goes down along, and the layer the
    /// walker's feet started on.
    mine_dir: Option<Vec3>,
    mine_from: Option<usize>,
    /// `Mine`: the stair's turns since a block last came out, and the
    /// seconds left of a walk away from a spot it cannot start in.
    mine_turns: u32,
    mine_walk_s: f32,
    /// `select`: the stack lifted out of a full hotbar goes to the trash,
    /// the pack having no room for it.
    sel_trash: bool,
    /// `Tame`: turf already dug once for an animal nothing carried fed.
    fed_turf: bool,
    /// `Fresh`: walks on to find a river or lake not in the loaded ground.
    fresh_walks: u32,
    /// `Revive`: the nearest the walk came to the bag across the ground, m,
    /// and when (night run: the walk held short of a bag in the sea for
    /// minutes, and the last shot waited on it).
    bag_best: Option<(f32, f32)>,
    /// The campfire (its cell) a waypoint was last put on, so a failed mark
    /// is not tried over and over.
    fire_mark_tried: Option<u32>,
    /// The unstick routine under way (owner, 2026-12-01: "No such thing as
    /// stuck in this game. Place down blocks to rescue self").
    unstick: Option<Unstick>,
    /// The unstick's water watch: the altitude while the bot asks to come
    /// up for air, and since when it has not risen.
    surf_anchor: Option<(f32, f32)>,
    /// The unstick's ground watch: where the bot last made three metres
    /// toward what it is going for, and when.
    held_anchor: Option<(Vec3, f32, f32)>,
    /// Seconds the eye has been out of the water during an unstick.
    unstick_dry_s: f32,
    /// The get-out routine's roof watch: the count of pillars refused for
    /// want of head room last seen, and until when (unstick seconds) it digs
    /// up through the roof before it builds again.
    roof_seen: (u32, f32),
    /// `Level`: the cell being worked, and cells given up on.
    level_cell: Option<u32>,
    level_skip: Vec<u32>,
    /// The queued act at the front has begun (its clock reset).
    injected_started: bool,
    /// Where the feet were, and when, for the readout's progress.
    think_anchor: Option<(Vec3, f32)>,
    /// Where the bot stood, its heading and pitch, when the plan was aimed.
    level_pose: Option<(Vec3, Vec3, f32)>,
    /// The plan the wide search found, kept while the aim is measured.
    level_target: Option<(u32, u8, u16, Vec<u32>)>,
    /// `Basin`: its top layer, one end and its long axis; the layer worked.
    basin_shape: Option<(u16, Vec3, Vec3)>,
    basin_layer: u16,
    /// `Basin`'s progress watch: the distance to the cell and since when.
    basin_walk: Option<(f32, f32)>,
    /// When `Basin` began felling the tree it is on.
    basin_tree_at: f32,
    /// When blocks were last dug for the unstick.
    blocks_dug_at: Option<f32>,
    /// Seconds the eye has been under water without a dive asked for: past
    /// [`SURFACE_AFTER_S`] the bot comes up for air, as a player does
    /// (2026-12-01, overnight 3: drowned twice, standing in a river after a
    /// drink and held under on a swim out, with the breath bar on screen).
    under_s: f32,
    /// Seconds of jump still held after coming up for air: the breath
    /// refills before the act takes the bot back under (overnight 3: let go
    /// the moment the eye cleared, it sank again, and drowned in 20 s dips).
    surfacing_s: f32,
    /// `Fresh`: the nearest river or lake water the map (M) shows, a unit
    /// direction, read once off the same data the map paints
    /// (`map::river_water`); each walk on heads for it (night run: ten
    /// minutes walked straight away from the start found none).
    fresh_toward: Option<Vec3>,
    /// `fresh_toward` is the live ground's water, looked for again each
    /// leg, not the map's.
    fresh_live: bool,
    /// A `Drink` has looked once for water by the feet in place of the
    /// shore act's.
    drink_retarget: bool,
    /// The F taps a `Drink` has made while F would drink, and when the last
    /// went (validation pass 3: a tap made after the aim slid off the water
    /// took no sip and was counted).
    drink_taps: u32,
    drink_tap_at: f32,
    /// The water a `Fresh` or `Shore` act ended facing: the `Drink` after
    /// it walks toward this point, not on along whatever heading the body
    /// has (overnight 5: it walked 25 s on past the river into a pit).
    drink_water: Option<Vec3>,
    /// Tame: the centre of the nearest herd of the wanted kind, walked to.
    herd_goal: Option<Vec3>,
    /// The hex route being walked (`mission-playthrough` 3.7), the goal it
    /// was planned to, and when.
    route: Option<(pbd_app::river_walk::HexRoute, Vec3, f32)>,
    /// When the last route plan found none: the next waits a second
    /// (2026-11-23: a failed plan cleared the route and its half-second
    /// wait with it, and the bot planned every frame, 32 ms each).
    route_failed_at: Option<f32>,
    /// When the last cell plan found no way or an empty leg: the next waits
    /// a second (2026-11-23: "planned 0 steps" every frame by the forge's
    /// pit, the game stalled).
    plan_failed_at: Option<f32>,
    /// Moving the hotbar's last stack into the pack for an empty hand: the
    /// stage, when it was reached, and the pack slot it goes to.
    stash: (u8, f32, Option<usize>),
    /// Seconds in water on a walk, for swimming out at the shore.
    water_s: f32,
    /// The shore it swims out to, and when it was found (found again every
    /// 5 s, not every frame: the search logs and costs).
    water_land: Option<(Vec3, f32)>,
    /// The nearest the swim out has come to the shore, and when; and the
    /// quarter turns taken round a wall.
    water_best: Option<(f32, f32)>,
    water_turns: u32,
    /// Where the feet were, newest last, for "moved in the last second".
    trail: Vec<(f32, Vec3)>,
    /// Cells the walker could not get into, by centre: planned round.
    route_block: Vec<Vec3>,
    /// Blocked steps on the way to the current target: only after a few is
    /// the target given up as out of reach.
    blocked_here: u32,
    /// `Mine`: the ore block it is cutting out of the wall, and the ones it
    /// could not get the crosshair on.
    ore_goal: Option<(u32, usize)>,
    ore_gave_up: HashSet<(u32, usize)>,
    /// An act's moment worth a still, taken after its frame.
    want_still: bool,
    /// The acts that have asked for a still this run, by kind.
    stilled: HashSet<&'static str>,
}

/// Everything the bot looks at, borrowed for a frame.
struct Sight<'a> {
    now: f32,
    dt: f32,
    feet: Vec3,
    up: Vec3,
    eye: Vec3,
    look: Vec3,
    heading: Vec3,
    pitch: f32,
    fine: &'a PlanetFine,
    contact: &'a PlanetContact,
    save: &'a WorldSave,
    slots: &'a pbd_core::inventory::Slots,
    tools: &'a pbd_core::inventory::Equipment,
    aim: Option<pbd_core::aim::Target>,
    /// The walker's own world (bot-pathfinding 9.8).
    walk: Option<pbd_app::walking::WalkQuery<'a>>,
    screen: Screen,
    fishery: Option<&'a pbd_app::fish::Fishery>,
    yard: Option<&'a pbd_app::husbandry::Farmyard>,
    /// The local origin, for the yard's local feet as planet points.
    origin: pbd_core::world_frame::SimOrigin,
    missions: &'a pbd_app::missions::Missions,
    chain: &'a pbd_core::missions::Chain,
    recipes: &'a pbd_app::config::Recipes,
    land: &'a [pbd_core::husbandry::LandSpecies],
    /// Where wild herds are placed (the bot heads for one it knows of).
    herds: &'a pbd_core::husbandry::HerdSettings,
    farm: &'a pbd_app::config::FarmConfig,
    gather: &'a pbd_app::config::GatherConfig,
    picker: Option<Tool>,
    picking: bool,
    tally: Tally,
    hour: f32,
    /// The map's view and the window's size, for pointing at the map.
    map_view: Option<super::map_screen::MapView>,
    window: Option<Vec2>,
    /// The ground clutter's odds and the world's day (`gather-by-hand`).
    odds: Option<pbd_core::scatter::Odds>,
    day: f64,
    /// Each mission card's middle on screen, logical pixels, by its place in
    /// the chain.
    cards: Vec<(usize, Vec2)>,
    /// The rod's cast: charge time, speeds and lift (`fauna.ron`).
    fishing: &'a pbd_core::fauna::FishingSettings,
    /// What the map has drawn (`MapGoal`): the base level's texels, the
    /// legend's raster layers, the layer chosen, and the legend's layer rows
    /// on screen, logical pixels, by layer index.
    map_texels: Option<std::sync::Arc<Vec<pbd_core::map::Texel>>>,
    map_layers: Vec<pbd_app::world_map::RasterLayer>,
    map_overlay: Option<super::map_screen::MapOverlay>,
    legend: Vec<(usize, Vec2)>,
    /// Every town's middle, a direction from the planet's centre.
    towns: Vec<Vec3>,
    /// The townsfolk drawn near: site, index, and their feet (planet-local).
    talkers: Vec<(u32, u32, Vec3)>,
    /// The town tree, once it is open (`town-missions-tree`).
    town: Option<&'a pbd_core::missions::Progress>,
    /// The talk, trade or board panel's buttons now spawned.
    talk_buttons: Vec<super::talk::TalkAction>,
    /// The towns' pieces: id, kind, the point to aim at, and the town's site.
    pieces: Vec<(u64, pbd_core::furniture::Kind, Vec3, Option<u32>)>,
    /// Whether the player sits or lies on a piece.
    sitting: bool,
    /// The container open under the pack: id, coins, its first filled slot.
    store_open: Option<(u64, u64, Option<usize>)>,
    /// The town jobs taken: id, kind, how many it asks, and whether done.
    jobs: Vec<(u64, pbd_core::economy::jobs::JobKind, u32, bool)>,
    /// Aboard a craft.
    aboard: bool,
    /// The path picker is up (`survival-mode` 6.5).
    path_picker: bool,
    /// F would drink the water ahead (`survival-mode` 6.6).
    can_drink: bool,
    /// A construction site's next piece near, and what F offers now.
    site_tick: Option<(Vec3, bool)>,
    f_offer: bool,
}

/// Of twelve ways round, the one whose generated ground three metres out
/// is lowest while still over the sea's level: a dry step-off's longest
/// drop (run 11).
fn lowest_dry_way(s: &Sight) -> Option<Vec3> {
    let ahead = tangent(s.heading, s.up).normalize_or_zero();
    if ahead == Vec3::ZERO {
        return None;
    }
    (0..12)
        .map(|k| Quat::from_axis_angle(s.up, k as f32 * std::f32::consts::TAU / 12.0) * ahead)
        .map(|way| (way, surface_height((s.feet + way * 3.0).normalize())))
        .filter(|(_, ground)| *ground > 0.5)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(way, ground)| {
            info!("showcase: step off: dry ground {ground:.1} m that way");
            way
        })
}

fn tangent(v: Vec3, up: Vec3) -> Vec3 {
    v - up * v.dot(up)
}

fn signed_angle(from: Vec3, to: Vec3, up: Vec3) -> f32 {
    up.dot(from.cross(to)).atan2(from.dot(to))
}

fn tool_named(name: &str) -> Option<Option<Tool>> {
    Some(match name {
        "hand" => None,
        "rod" => Some(Tool::Rod),
        "shovel" => Some(Tool::Shovel),
        "pickaxe" => Some(Tool::Pickaxe),
        "axe" => Some(Tool::Axe),
        _ => return None,
    })
}

/// Whether `item` is what a name asks for: an item's code, or `seed` for
/// any seed, `fish` for any fish, `dish` for anything cooked.
fn wanted(name: &str, item: Item) -> bool {
    match (name, item) {
        ("fish", Item::Fish(_)) => true,
        ("seed", Item::Good(good)) => pbd_core::farming::Crop::of_seed(good).is_some(),
        // Any of the ground's own blocks, kept for building out (unstick).
        ("blocks", item) => junk_block(item),
        _ => pbd_core::station::item_named(name) == Some(item),
    }
}

fn carried(slots: &pbd_core::inventory::Slots, name: &str) -> u32 {
    (0..CARRIED)
        .filter_map(|k| slots.get(k))
        .filter(|s| wanted(name, s.item))
        .map(|s| u32::from(s.count))
        .sum()
}

const DIGITS: [KeyCode; SLOTS] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Digit0,
];

impl Bot {
    fn record<'a>(&mut self, s: &Sight<'a>, key: u32) -> Option<&'a pbd_app::planet::GpuCell> {
        let version = s.fine.version;
        if self.index.as_ref().is_none_or(|(v, _)| *v != version) {
            let map = s
                .fine
                .set
                .finest_records()
                .iter()
                .enumerate()
                .map(|(i, r)| (r.key(), i))
                .collect();
            self.index = Some((version, map));
        }
        let i = *self.index.as_ref()?.1.get(&key)?;
        s.fine.set.finest_records().get(i)
    }

    /// Whether a cell's ground as it is now is earth a shovel tills, with
    /// open air over it.
    fn tillable_now(&mut self, s: &Sight, key: u32) -> bool {
        let Some(top) = self.top_of(s, key) else {
            return false;
        };
        let Some(layer) = pbd_core::column::layer_at(top.length() - planet_radius() - 0.5) else {
            return false;
        };
        digging::material_of(s.fine, s.save, (key, layer)).is_some_and(pbd_core::farming::tillable)
            && digging::material_of(s.fine, s.save, (key, layer + 1)) == Some(Material::Air)
    }

    fn top_of(&mut self, s: &Sight, key: u32) -> Option<Vec3> {
        let r = self.record(s, key)?;
        let d = Vec3::from_slice(&r.direction_height[..3]).normalize_or(s.up);
        let generated = d * (planet_radius() + r.direction_height[3]);
        if s.save.edits.for_cell(key).is_empty() {
            return Some(generated);
        }
        // Edited: the ground as it is now, a dug cell's floor or a built
        // one's top, within six layers of the generated ground (2026-11-22:
        // a field tilled in the floor of the bot's own pit).
        let Some(mut layer) = pbd_core::column::layer_at(r.direction_height[3] - 0.5) else {
            return Some(generated);
        };
        let solid = |l: usize| {
            digging::material_of(s.fine, s.save, (key, l))
                .is_some_and(|m| m != Material::Air && !m.is_water())
        };
        for _ in 0..6 {
            if solid(layer) || layer == 0 {
                break;
            }
            layer -= 1;
        }
        for _ in 0..6 {
            if !solid(layer + 1) {
                break;
            }
            layer += 1;
        }
        Some(d * (planet_radius() + pbd_core::column::layer_altitude(layer) + 1.0))
    }

    /// Turn the look toward a direction and pitch, smoothly. Whether it is
    /// there.
    fn steer(&mut self, s: &Sight, out: &mut Intent, toward: Vec3, pitch: f32) -> bool {
        let want = tangent(toward, s.up).normalize_or(s.heading);
        let yaw = signed_angle(s.heading, want, s.up);
        // Up to 88 degrees, under the walker's own 89: straight down onto
        // the column the feet stand on (the pillar, design 10).
        let dp = pitch.clamp(-1.535, 1.535) - s.pitch;
        let ease = (s.dt * 7.0).min(1.0);
        let max = TURN_RATE * s.dt;
        let step_yaw = (yaw * ease).clamp(-max, max);
        let step_pitch = (dp * ease).clamp(-max, max);
        out.look = Vec2::new(-step_yaw / PER_PIXEL, -step_pitch / PER_PIXEL);
        yaw.abs() < AIMED && dp.abs() < AIMED
    }

    /// Look at a point.
    fn aim_at(&mut self, s: &Sight, out: &mut Intent, point: Vec3) -> bool {
        let d = (point - s.eye).normalize_or(s.look);
        let pitch = d.dot(s.up).clamp(-1.0, 1.0).asin();
        self.steer(s, out, d, pitch)
    }

    /// Walk toward a point on the ground, hopping what stalls it. Whether it
    /// has arrived; `stuck` after seconds of not getting anywhere.
    /// The walk's stuck clock: seconds with under half a metre covered in
    /// the last second.
    fn track_headway(&mut self, s: &Sight) {
        self.trail.push((s.now, s.feet.normalize_or(s.up)));
        let keep = s.now - 3.0;
        self.trail.retain(|(t, _)| *t >= keep);
        let headway = pbd_app::river_walk::moved_in_last_second(&self.trail);
        if headway.is_some_and(|m| m < 0.5) {
            self.stuck_s += s.dt;
        } else {
            self.stuck_s = 0.0;
        }
    }

    fn walk_to(&mut self, s: &Sight, out: &mut Intent, point: Vec3, within: f32) -> Walked {
        let to = tangent(point - s.feet, s.up);
        let dist = to.length();
        if dist < within {
            self.walk_anchor = None;
            self.route = None;
            self.nearest = None;
            return Walked::There;
        }
        // The watchdog: a minute and not three metres from where it was,
        // whatever it walks to (the same thing tried over and over, a new
        // tree each time, tools swapped back and forth): up and out, and
        // every plan and avoided cell forgotten.
        match self.nearest {
            Some((anchor, _, since)) if tangent(s.feet - anchor, s.up).length() < 3.0 => {
                if s.now - since > 60.0 && !self.climbing_out {
                    warn!(
                        "showcase: not three metres in a minute ({dist:.1} m from the goal); up and out, then plan again"
                    );
                    self.climbing_out = true;
                    self.climb_to = Some(point.length() - planet_radius());
                    self.plan = None;
                    self.plan_avoid.clear();
                    self.through = None;
                    self.route = None;
                    self.nearest = Some((s.feet, dist, s.now));
                }
            }
            _ => self.nearest = Some((s.feet, dist, s.now)),
        }
        // No headway for a while: face the way and dig through.
        self.track_headway(s);
        // Twenty seconds swimming on a walk: out at the nearest shore's
        // standing place, then on (2026-11-23: treading water at a cliff
        // drifts enough that "no headway" never held; eight minutes in the
        // sea 121 m from the goal, the planner finding no way by water).
        // The sea is not in the columns (open air under its level is the
        // sea), so "wet feet" alone missed it (2026-11-23: no swim out at all
        // under the sea against a wall).
        let in_sea = s.feet.length() - planet_radius() < 0.0 && surface_height(s.up) < 0.0;
        if feet_wet(s) || in_sea {
            self.water_s += s.dt;
        } else {
            self.water_s = 0.0;
            self.water_best = None;
            self.water_turns = 0;
        }
        if self.water_s > 20.0 && dist > 5.0 {
            if self.water_land.is_none_or(|(_, at)| s.now - at > 5.0) {
                // The shore the search finds, but after the first 15 s
                // swimming at it that come no nearer, a quarter turn each time
                // round the wall that holds the way (2026-11-23: under the
                // sea against a wall, the shore on top of it).
                // MEASUREMENT (2026-11-23: a 2.6 s main-thread frame a moment
                // after a shore search, at sea): the search's own time.
                let started = std::time::Instant::now();
                let land = shore(s, false).map_or_else(|| dry_ground(s), |(_, stand)| stand);
                let took = started.elapsed().as_secs_f32() * 1000.0;
                if took > 20.0 {
                    info!("showcase: SHORE_TIME {took:.0} ms");
                }
                let near = tangent(land - s.feet, s.up).length();
                let held = self
                    .water_best
                    .is_some_and(|(best, since)| near > best - 2.0 && s.now - since > 15.0);
                let land = if held {
                    self.water_turns += 1;
                    let way = tangent(land - s.feet, s.up).normalize_or(s.heading);
                    let turned = Quat::from_axis_angle(
                        s.up,
                        std::f32::consts::FRAC_PI_2 * self.water_turns as f32,
                    ) * way;
                    info!("showcase: the shore not nearer in 15 s; a quarter turn round");
                    self.water_best = Some((near, s.now));
                    s.feet + turned * 15.0
                } else {
                    if self.water_best.is_none_or(|(best, _)| near < best - 2.0) {
                        self.water_best = Some((near, s.now));
                    }
                    land
                };
                self.water_land = Some((land, s.now));
            }
            let land = self.water_land.map_or(s.feet, |(p, _)| p);
            out.held.insert(KeyCode::Space);
            out.held.insert(KeyCode::KeyW);
            self.steer(s, out, tangent(land - s.feet, s.up), 0.3);
            if (s.now % 3.0) < s.dt {
                info!(
                    "showcase: in the water {:.0} s; out at the nearest shore",
                    self.water_s
                );
            }
            return Walked::Going;
        }
        // Stuck under ground: up and out first, a block under the feet at a
        // time (owner, 2026-11-20: "dig straight up and place dirt blocks
        // below feet").
        // An act that walks without digging (the hunt) digs only when it
        // is trapped (owner, 2026-11-29: digging at the ground in the hunt).
        // Held ten seconds at a wall the route cannot round (a river's bank
        // two cells up, 2026-11-29) is trapped too, and digs through.
        let may_dig = !self.no_dig || self.trapped(s) || self.stuck_s > 10.0;
        if may_dig && (self.climbing_out || self.stuck_s > 6.0) && self.up_and_out(s, out) {
            return Walked::Going;
        }
        // Under water (a flooded hole, off a bank): up and on toward the
        // point, as a player swims out.
        if s.eye.length() - planet_radius() < -0.2 && surface_height(s.up) < 0.5 {
            out.held.insert(KeyCode::Space);
            out.held.insert(KeyCode::KeyW);
            // Held at a bank too high the way of the point: out at the
            // lowest bank near instead (2026-11-23: 9 minutes in a lake
            // swimming at a bank toward a herd 148 m off).
            let toward = if self.stuck_s > 6.0 {
                tangent(dry_ground(s) - s.feet, s.up)
            } else {
                to
            };
            self.steer(s, out, toward, 0.3);
            if (s.now % 3.0) < s.dt {
                info!("showcase: under water; swimming up and on");
            }
            return Walked::Going;
        }
        // A long walk goes over the surface (`bot-path-planner` design 9):
        // the planner's legs tunnel where a walk round is longer (2026-11-22:
        // a quarter of an hour under a desert, 190 m short). The planner takes
        // the last 40 m, the walker below ground, and 20 s after the surface
        // route is held.
        let below_surface = s.feet.length() - planet_radius() < surface_height(s.up) - 1.5;
        if dist > 40.0 && !below_surface && s.now >= self.surface_off_until {
            if self.stuck_s > 4.0 {
                info!("showcase: held on the surface route; the planner for 20 s");
                self.surface_off_until = s.now + 20.0;
                self.route = None;
            } else if let Some(walked) = self.follow_route(s, out, point) {
                self.plan = None;
                return walked;
            }
        }
        // The planned walk over cells and layers (`bot-path-planner`); the
        // older heuristics below only when no plan is found.
        if let Some(walked) = self.follow_plan(s, out, point) {
            return walked;
        }
        if may_dig
            && (self.through.is_some() || self.stuck_s > 4.0)
            && self.dig_through(s, out, point)
        {
            return Walked::Going;
        }
        if !self.in_pit(s)
            && s.now >= self.climb_until
            && let Some(walked) = self.follow_route(s, out, point)
        {
            return walked;
        }
        if self.detour_s > 0.0 {
            self.detour_s -= s.dt;
            out.held.insert(KeyCode::KeyW);
            let right = s.heading.cross(s.up);
            self.steer(s, out, s.heading + right * 0.02, -0.1);
            return Walked::Going;
        }
        // Round the nearest hole the bot dug that lies on the way.
        let dir = to / dist;
        let blocking = self
            .holes
            .iter()
            .filter_map(|h| {
                let rel = tangent(*h - s.feet, s.up);
                let along = rel.dot(dir);
                let lateral = rel - dir * along;
                (along > 0.3 && along < dist && lateral.length() < 1.9)
                    .then_some((along, *h, lateral))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let to = match blocking {
            Some((_, hole, lateral)) => {
                let side = if lateral.length() > 0.05 {
                    -lateral.normalize()
                } else {
                    dir.cross(s.up)
                };
                tangent(hole + side * 2.8 - s.feet, s.up)
            }
            None => to,
        };
        let facing = self.steer(s, out, to, -0.12);
        let yaw = signed_angle(s.heading, to.normalize_or(s.heading), s.up);
        let _ = facing;
        if yaw.abs() < 0.6 {
            out.held.insert(KeyCode::KeyW);
            if dist > 18.0 {
                out.held.insert(KeyCode::ShiftLeft);
            }
        }
        // In a hole of its own digging: up out of it, as a player does,
        // a block set under the feet at the top of each jump.
        // In the sea (roamed off the shore): up and back to dry land.
        if surface_height(s.up) < -0.3 && (point.length() - planet_radius()) > 0.0 {
            out.taps.push(KeyCode::Space);
        }
        // Or stuck twice over in the same spot: a trench of its own digging
        // the pit test misses. Up a few blocks, then on.
        // The climb (a block under the feet at a jump's top) only out of a
        // hole: on open ground stalled twice it is a jump-and-dig loop.
        if self.in_pit(s) || (s.now < self.climb_until && self.trapped(s)) {
            self.climb(s, out);
            return Walked::Going;
        }
        self.climb_s = 0.0;
        let (anchor, since) = *self.walk_anchor.get_or_insert((s.feet, s.now));
        // Ground covered, not a jump up and down.
        if tangent(s.feet - anchor, s.up).length() > 0.8 {
            self.walk_anchor = Some((s.feet, s.now));
        } else {
            let stalled = s.now - since;
            // Measure the ledge before jumping (owner, 2026-11-29: "should
            // measure height before jumping"): a jump clears about one
            // cell, so a rise higher than that is routed round at once.
            let ahead = (s.feet + s.heading * 1.0).normalize_or(s.up);
            let rise = surface_height(ahead) - (s.feet.length() - planet_radius());
            let clearable = jump_clears(rise);
            if clearable && stalled > 0.8 && (stalled % 0.8) < s.dt * 1.5 {
                out.taps.push(KeyCode::Space);
            }
            // Loop guard: three jumps here without ground covered, or a
            // ledge too high to jump, and another way is tried.
            if stalled > 2.6 || (!clearable && stalled > 0.8) {
                if !clearable {
                    info!("showcase: ledge {rise:.1} m ahead, too high to jump; round it");
                }
                // Round it: a quarter turn and a few steps.
                self.walk_anchor = Some((s.feet, s.now));
                self.detour_s = 1.5;
                let here = self
                    .stuck_at
                    .filter(|p| tangent(*p - s.feet, s.up).length() < 2.0);
                if here.is_some() {
                    self.climb_until = s.now + 4.5;
                    self.stuck_at = None;
                } else {
                    self.stuck_at = Some(s.feet);
                }
                return Walked::Stuck;
            }
        }
        Walked::Going
    }

    /// Up and out of a hole (`bot-path-planner` design 5.1, `place-underfoot`):
    /// the block over the head dug if solid, then a block placed under the
    /// feet (the game lifts the player onto it), until no solid block stands
    /// over the head within eight metres. Whether it is still at it.
    fn up_and_out(&mut self, s: &Sight, out: &mut Intent) -> bool {
        use path::Ground as _;
        let records = s.fine.set.finest_records();
        let Some(here) = s
            .contact
            .finest_key(s.up)
            .and_then(|key| s.fine.set.finest_index_of(key))
        else {
            self.climbing_out = false;
            return false;
        };
        let ground = LiveGround {
            s,
            axe_logs: s.gather.0.axe_logs,
            cache: Default::default(),
            avoid: &[],
        };
        let altitude = s.feet.length() - planet_radius();
        let Some(feet) = pbd_core::column::layer_at(altitude + 0.2) else {
            self.climbing_out = false;
            return false;
        };
        let covered = (feet + 2..feet + 10).any(|l| ground.block(here, l).solid());
        let sky_open = !covered;
        // An open pit: every neighbour solid at the chest, nowhere to step.
        let walled = ground
            .neighbours(here)
            .into_iter()
            .all(|n| ground.block(n, feet + 1).solid());
        // Sent up by the watchdog: until the feet are at the goal's height.
        // Or in a pit of its own digging, open to the sky but deeper than a
        // step, and held: up to the ground's surface, a block under the feet
        // at a time (2026-11-22: five minutes in a pit by the turnip field
        // facing a two-block wall, the same plan made every six seconds).
        // Only a walk sends it here; a mine's stair down is not a pit.
        let in_pit = altitude < surface_height(s.up) - 1.5 && self.stuck_s > 6.0;
        let below = self.climb_to.is_some_and(|to| altitude < to - 0.5) || in_pit;
        let covered = covered || walled || below;
        // In water the way out is to swim up, not to build: the pack does
        // not open there, so the block to stand on never comes to hand
        // (2026-11-21: 5 m down in a flooded pit, 6 minutes picking a block).
        let in_water = ground.block(here, feet) == path::Block::Water
            || ground.block(here, feet + 1) == path::Block::Water;
        if in_water && !self.lmb_down {
            if self.climbing_out {
                info!("showcase: up and out: in water; swimming up instead");
            }
            self.climbing_out = false;
            self.climb_out_s = 0.0;
            if covered {
                out.held.insert(KeyCode::Space);
            }
            // Held in water above the sea's level (a lake): the walk's swim
            // is for water under it, so out at the lowest bank near, up and
            // on (2026-11-23: in a lake, this and the dig out took turns
            // every frame for six minutes).
            // Twenty seconds in water on a walk: out at the nearest shore's
            // standing place, swimming (2026-11-23: treading water at a
            // cliff drifts enough that "no headway" never held, eight
            // minutes in the sea 121 m from the goal).
            if self.stuck_s > 6.0 {
                out.held.insert(KeyCode::Space);
                out.held.insert(KeyCode::KeyW);
                if self.water_land.is_none_or(|(_, at)| s.now - at > 5.0) {
                    let land = shore(s, false).map_or_else(|| dry_ground(s), |(_, stand)| stand);
                    self.water_land = Some((land, s.now));
                }
                let land = self.water_land.map_or(s.feet, |(p, _)| p);
                self.steer(s, out, tangent(land - s.feet, s.up), 0.3);
                return true;
            }
            return false;
        }
        if !covered {
            if self.climbing_out {
                info!("showcase: up and out: open sky over the head");
                self.climb_fails = 0;
            }
            self.pit_leave = None;
            self.climbing_out = false;
            self.climb_to = None;
            self.climb_out_s = 0.0;
            return false;
        }
        if !self.climbing_out {
            info!("showcase: up and out: stuck under ground; building up");
            self.climbing_out = true;
            self.climb_out_s = 0.0;
        }
        self.climb_out_s += s.dt;
        // Ninety seconds, and five more for every metre still to climb.
        let to_climb = self.climb_to.map_or(0.0, |to| (to - altitude).max(0.0));
        if self.climb_out_s > 90.0 + 5.0 * to_climb {
            self.climb_fails += 1;
            let way = pit_leave_way(s.heading, s.up, self.climb_fails);
            warn!(
                "showcase: up and out: gave up after 90 s ({} in a row); walking away {:.0} degrees round",
                self.climb_fails,
                pit_leave_turn(self.climb_fails).to_degrees()
            );
            self.pit_leave = Some((way, s.now + PIT_LEAVE_S));
            self.climbing_out = false;
            self.climb_to = None;
            self.climb_out_s = 0.0;
            self.stuck_s = 0.0;
            return false;
        }
        let centre = Vec3::from_slice(&records[here].direction_height[..3]).normalize();
        let key = records[here].key();
        // Walking away after a give-up: along the pit, jumping, a new way
        // each time.
        if let Some((way, until)) = self.pit_leave {
            if s.now < until {
                self.steer(s, out, way, 0.0);
                out.held.insert(KeyCode::KeyW);
                if (s.now % 0.8) < s.dt * 1.5 {
                    out.taps.push(KeyCode::Space);
                }
                return true;
            }
            self.pit_leave = None;
        }
        // A rim one block up with room over it: jumped, nothing dug or
        // placed (a one-block pit). Another rim on each failure.
        let step_clear = |n: usize| {
            ground.block(n, feet).solid()
                && !ground.block(n, feet + 1).solid()
                && !ground.block(n, feet + 2).solid()
                && !ground.block(here, feet + 2).solid()
        };
        let rims: Vec<(usize, f32)> = ground
            .neighbours(here)
            .into_iter()
            .filter(|&n| step_clear(n))
            .map(|n| {
                let c = ground.centre(n);
                (
                    n,
                    tangent(c - centre, s.up).normalize_or_zero().dot(s.heading),
                )
            })
            .collect();
        if sky_open && let Some(n) = pit_exit_choice(rims, self.climb_fails) {
            let to = tangent(
                ground.centre(n) * planet_radius() - s.feet.normalize_or(s.up) * planet_radius(),
                s.up,
            );
            self.steer(s, out, to, -0.1);
            out.held.insert(KeyCode::KeyW);
            if (s.now % 0.8) < s.dt * 1.5 {
                out.taps.push(KeyCode::Space);
            }
            return true;
        }
        // The head room first: the whole column over the head dug to the sky,
        // lowest first, with each block's tool (the owner, 2026-11-22, out of
        // the bot's tunnel: the pickaxe, the column dug to the grass, then a
        // block under the feet at a time).
        // From the head's own layer up: the game's head room for a block
        // under the feet is the two layers over it, and the head's layer read
        // off the feet can be one short (2026-11-22: "No room above", 400
        // places refused in a shaft, the block over the head never dug).
        // Dug on the way up: what the planner digs, and tilled soil over the
        // head (a field's edge the planner walks on, `Never` to it).
        let in_the_way = |cell: usize, l: usize| {
            matches!(ground.block(cell, l), path::Block::Dig(_))
                || digging::material_of(s.fine, s.save, (records[cell].key(), l))
                    == Some(Material::Tilled)
        };
        let over = (feet + 1..feet + 12)
            .find(|&l| in_the_way(here, l))
            .unwrap_or(feet + 2);
        // Only what the arm reaches: a block up past an open gap (an
        // overhang, a cliff's lip) is not dug at, it is built up to
        // (owner, 2026-11-23: "bot stuck digging blocks it cant reach").
        let reachable = over <= feet + 4;
        if in_the_way(here, over) && reachable {
            let material =
                digging::material_of(s.fine, s.save, (key, over)).unwrap_or(Material::Soil);
            if self.fetch_tool(s, out, Self::tool_for(material)) {
                return true;
            }
            let at = centre * (planet_radius() + pbd_core::column::layer_altitude(over) + 0.5);
            let aimed = self.aim_at(s, out, at);
            out.lmb = aimed || self.lmb_down;
            return true;
        }
        // Out of reach it is no bar: built up to, as above (2026-11-23: an
        // unreachable block that is never dug gave up and began again every
        // frame, the bot held in its pit for minutes).
        if reachable && ground.block(here, over) == path::Block::Never {
            // Something never dug over the head (a station, a lamp, a tree's
            // ground, unloaded ground): out sideways, not up. Giving up here
            // began the climb again the next frame (2026-11-23: in a tunnel
            // of its own planning, "building up" logged 5408 times in four
            // minutes, the bot never moving).
            if self.never_over != Some((key, over)) {
                info!(
                    "showcase: up and out: {:?} over the head at layer {over} (feet {feet}); out sideways",
                    digging::material_of(s.fine, s.save, (key, over))
                );
                self.never_over = Some((key, over));
            }
            let neighbours = ground.neighbours(here);
            let room =
                |n: usize| !ground.block(n, feet).solid() && !ground.block(n, feet + 1).solid();
            if let Some(n) = neighbours.iter().copied().find(|&n| room(n)) {
                let to =
                    ground.centre(n) * (planet_radius() + pbd_core::column::layer_altitude(feet));
                self.steer(s, out, tangent(to - s.feet, s.up), 0.0);
                out.held.insert(KeyCode::KeyW);
                return true;
            }
            // None open: dig into the nearest that can be dug, chest first.
            let dig = neighbours.iter().copied().find_map(|n| {
                [feet + 1, feet]
                    .into_iter()
                    .find(|&l| matches!(ground.block(n, l), path::Block::Dig(_)))
                    .map(|l| (n, l))
            });
            if let Some((n, l)) = dig {
                let material = digging::material_of(s.fine, s.save, (records[n].key(), l))
                    .unwrap_or(Material::Soil);
                if self.fetch_tool(s, out, Self::tool_for(material)) {
                    return true;
                }
                let at = ground.centre(n)
                    * (planet_radius() + pbd_core::column::layer_altitude(l) + 0.5);
                let aimed = self.aim_at(s, out, at);
                out.lmb = aimed || self.lmb_down;
                return true;
            }
            self.climbing_out = false;
            return false;
        }
        // Then a block under the feet, looking straight down (88 degrees:
        // at 83 the look met a neighbour's top from the rim, and every place
        // was refused), bare hands and a block in the slot; the game lifts
        // the walker onto it. The stair below if no block comes to hand.
        let block = |item: Item| {
            matches!(
                item,
                Item::Block(
                    Material::Soil
                        | Material::Dirt
                        | Material::Grass
                        | Material::Stone
                        | Material::Sand
                        | Material::DryGrass
                        | Material::JungleGrass
                        | Material::DesertSand
                )
            )
        };
        // The game asks for room over the cell under the EYE, which from a
        // cell's rim is a neighbour of the feet's (2026-11-22: "No room
        // above", the feet's column clear, the eye's not): its two layers
        // over the feet's ground dug too, each with its own tool.
        if let Some(eye_key) = s.contact.finest_key(s.eye.normalize_or(s.up))
            && eye_key != key
            && let Some(eye_cell) = records.iter().position(|r| r.key() == eye_key)
        {
            let eye_centre = ground.centre(eye_cell);
            for layer in [feet, feet + 1] {
                if in_the_way(eye_cell, layer) {
                    let material = digging::material_of(s.fine, s.save, (eye_key, layer))
                        .unwrap_or(Material::Soil);
                    if self.fetch_tool(s, out, Self::tool_for(material)) {
                        return true;
                    }
                    let at = eye_centre
                        * (planet_radius() + pbd_core::column::layer_altitude(layer) + 0.5);
                    let aimed = self.aim_at(s, out, at);
                    out.lmb = aimed || self.lmb_down;
                    return true;
                }
            }
        }
        let carried_block = (0..CARRIED).any(|k| s.slots.get(k).is_some_and(|st| block(st.item)));
        if carried_block && self.climb_out_s % 30.0 < 20.0 {
            if self.fetch_tool(s, out, None) {
                return true;
            }
            match self.select(s, out, &block) {
                Status::Running => return true,
                Status::Fail(_) => {}
                Status::Done => {
                    self.steer(s, out, s.heading, -1.535);
                    if s.pitch < -1.5 && (s.now % 0.6) < s.dt * 1.5 {
                        out.rmb_tap = true;
                    }
                    return true;
                }
            }
        }
        // Then a stair up, dug with the right tool (owner, 2026-11-22: "the
        // only reason youd be stuck is if you used the wrong tool"): the next
        // cell along the heading, its two layers over the feet's dug open
        // with the pickaxe for stone and the shovel for earth, then walked
        // into, the walker's auto step taking the one block up. No jump and
        // no block set under the feet: in the bot's own tunnels both failed
        // for an hour (design 7), the walker held fast.
        let step_up = feet + 1;
        let fits = |n: usize| {
            ground.block(n, feet).solid()
                && [step_up, step_up + 1]
                    .iter()
                    .all(|&l| ground.block(n, l) == path::Block::Open || in_the_way(n, l))
        };
        let along = |n: usize| {
            let c = ground.centre(n);
            tangent(c - centre, s.up).normalize_or_zero().dot(s.heading)
        };
        let stairs: Vec<(usize, f32)> = ground
            .neighbours(here)
            .into_iter()
            .filter(|&n| fits(n))
            .map(|n| (n, along(n)))
            .collect();
        let Some(next) = pit_exit_choice(stairs, self.climb_fails) else {
            warn!("showcase: up and out: no cell round to stair up into");
            self.climbing_out = false;
            return false;
        };
        let next_key = records[next].key();
        let next_centre = ground.centre(next);
        // The step's blocks, highest first, so nothing falls on the walker.
        for layer in [step_up + 1, step_up] {
            if in_the_way(next, layer) {
                let material = digging::material_of(s.fine, s.save, (next_key, layer))
                    .unwrap_or(Material::Soil);
                if self.fetch_tool(s, out, Self::tool_for(material)) {
                    return true;
                }
                let at =
                    next_centre * (planet_radius() + pbd_core::column::layer_altitude(layer) + 0.5);
                let aimed = self.aim_at(s, out, at);
                out.lmb = aimed || self.lmb_down;
                if (s.now % 2.0) < s.dt {
                    info!(
                        "showcase: up and out: digging {material:?} at {next_key}/{layer} for a stair up"
                    );
                }
                return true;
            }
        }
        // Open: walk into it, the auto step lifts the walker a block.
        let to = tangent(
            next_centre * planet_radius() - s.feet.normalize_or(s.up) * planet_radius(),
            s.up,
        );
        self.steer(s, out, to, -0.1);
        out.held.insert(KeyCode::KeyW);
        if (s.now % 0.8) < s.dt * 1.5 {
            out.taps.push(KeyCode::Space);
        }
        true
    }

    /// Follow a plan to `point` over cells and layers (`bot-path-planner`
    /// design 3): each step's blocks dug with their own tool, then the step
    /// walked into; planned again when the goal moves, a leg ends, a step is
    /// not reached in 6 s or a block will not break in 8 s. `None` when no
    /// plan is found, or the plan has arrived (the last metre is walked
    /// straight at the point).
    fn follow_plan(&mut self, s: &Sight, out: &mut Intent, point: Vec3) -> Option<Walked> {
        // Cells by key: the contact tier holds its own (maybe older) set, so
        // its indices are not the fine set's; a key is the same in both.
        let index_of = |key: u32| s.fine.set.finest_index_of(key);
        let Some(here) = s.contact.finest_key(s.up).and_then(index_of) else {
            if (s.now % 5.0) < s.dt {
                info!("showcase: plan: the feet's cell is not in the fine set");
            }
            return None;
        };
        let Some(goal_cell) = s
            .contact
            .finest_key(point.normalize_or(s.up))
            .and_then(index_of)
        else {
            if (s.now % 5.0) < s.dt {
                info!("showcase: plan: the goal's cell is not loaded");
            }
            return None;
        };
        if self.plan_avoid_for.is_none_or(|g| g.distance(point) > 1.5) {
            self.plan_avoid.clear();
            self.plan_avoid_for = Some(point);
        }
        let avoid = std::mem::take(&mut self.plan_avoid);
        let walked = self.follow_plan_with(s, out, point, here, goal_cell, &avoid);
        if self.plan_avoid.is_empty() {
            self.plan_avoid = avoid;
        } else {
            let mut more = avoid;
            more.append(&mut self.plan_avoid);
            self.plan_avoid = more;
        }
        walked
    }

    fn follow_plan_with(
        &mut self,
        s: &Sight,
        out: &mut Intent,
        point: Vec3,
        here: usize,
        goal_cell: usize,
        avoid: &[usize],
    ) -> Option<Walked> {
        use path::Ground as _;
        let altitude = s.feet.length() - planet_radius();
        let ground = LiveGround {
            s,
            axe_logs: s.gather.0.axe_logs,
            cache: Default::default(),
            avoid,
        };
        // The layer the feet stand in: the one over the first solid block
        // under them (the walker's feet ride a little over the block's top,
        // and the layer of the raw altitude can be air over air).
        let mut feet = pbd_core::column::layer_at(altitude + 0.2)?;
        // Standing on the rim of a cell beside its own (a narrow trench, a
        // step's edge): the plan starts from the cell that bears the feet,
        // the nearest neighbour with ground at the feet.
        let mut here = here;
        if feet > 0 && !ground.block(here, feet - 1).solid() {
            let bearer = ground
                .neighbours(here)
                .into_iter()
                .filter(|&n| ground.block(n, feet - 1).solid() && !ground.block(n, feet).solid())
                .max_by(|&a, &b| {
                    ground
                        .centre(a)
                        .dot(s.up)
                        .total_cmp(&ground.centre(b).dot(s.up))
                });
            if let Some(n) = bearer {
                here = n;
            }
        }
        for _ in 0..3 {
            if feet == 0 || ground.block(here, feet - 1).solid() {
                break;
            }
            feet -= 1;
        }
        let stale = self.plan.as_ref().is_none_or(|run| {
            run.goal.distance(point) > 1.5
                || (run.plan.steps.is_empty() && !run.plan.arrives)
                || s.now - run.step_since > 6.0
                || run.dig_since > 8.0
        });
        if stale {
            if self.plan.as_ref().is_some_and(|run| s.now - run.made < 0.5) {
                return Some(Walked::Going);
            }
            if self.plan_failed_at.is_some_and(|at| s.now - at < 1.0) {
                return None;
            }
            let was = self
                .plan
                .as_ref()
                .filter(|run| run.goal.distance(point) <= 1.5)
                .map_or(s.tools.held(), |run| run.was);
            // MEASUREMENT (owner's F3, 2026-11-22: p99 287 ms on the walk to
            // a reef): the planner's own time, logged when it is long.
            let started = std::time::Instant::now();
            let planned = path::plan(&ground, here, feet, goal_cell, planet_radius());
            let took_ms = started.elapsed().as_secs_f32() * 1000.0;
            if took_ms > 8.0 {
                info!(
                    "showcase: PLAN_TIME {took_ms:.1} ms ({} steps)",
                    planned.as_ref().map_or(0, |p| p.steps.len())
                );
            }
            let Some(plan) = planned else {
                info!("showcase: plan: no plan from {here}/{feet} to {goal_cell}");
                self.plan = None;
                self.plan_failed_at = Some(s.now);
                return None;
            };
            info!(
                "showcase: planned {} steps ({} digs){}",
                plan.steps.len(),
                plan.steps.iter().map(|st| st.digs.len()).sum::<usize>(),
                if plan.arrives { "" } else { ", a leg" }
            );
            // Nowhere to go from here (every way round avoided): forget the
            // avoided cells and let the plain walk try this frame.
            if plan.steps.is_empty() && !plan.arrives {
                self.plan_avoid.clear();
                self.plan = None;
                self.plan_failed_at = Some(s.now);
                return None;
            }
            self.plan_failed_at = None;
            if let Some(first) = plan.steps.first() {
                let d = ground.centre(first.cell);
                info!(
                    "showcase: plan: first step layer {} (feet {feet}, here {here}) {:.1} m off, digs {:?}; there {:?} / {:?} / {:?}; feet column here {:?} / {:?}",
                    first.layer,
                    tangent(
                        d * planet_radius() - s.feet.normalize_or(s.up) * planet_radius(),
                        s.up
                    )
                    .length(),
                    first.digs,
                    ground.block(first.cell, first.layer.saturating_sub(1)),
                    ground.block(first.cell, first.layer),
                    ground.block(first.cell, first.layer + 1),
                    ground.block(here, feet.saturating_sub(1)),
                    ground.block(here, feet),
                );
            }
            self.plan = Some(PlanRun {
                plan,
                goal: point,
                made: s.now,
                step_since: s.now,
                dig_since: 0.0,
                was,
            });
        }
        let mut run = self.plan.take()?;
        // Steps already stood in, their digs done, are done.
        while run.plan.steps.first().is_some_and(|st| {
            // In its cell, or within 0.6 m of its middle (the feet on a
            // cell's edge read as the neighbour's).
            (st.cell == here
                || tangent(
                    ground.centre(st.cell) * planet_radius()
                        - s.feet.normalize_or(s.up) * planet_radius(),
                    s.up,
                )
                .length()
                    < 0.6)
                && st.layer.abs_diff(feet) <= 1
                && st
                    .digs
                    .iter()
                    .all(|&(c, l)| !matches!(ground.block(c, l), path::Block::Dig(_)))
        }) {
            run.plan.steps.remove(0);
            run.step_since = s.now;
        }
        let Some(step) = run.plan.steps.first().cloned() else {
            let arrived = run.plan.arrives;
            // Arrived: the act's own tool back in hand, then the last metre
            // straight at the point.
            if arrived && s.tools.held() != run.was && self.fetch_tool(s, out, run.was) {
                self.plan = Some(run);
                return Some(Walked::Going);
            }
            // A leg run out where its only step was done as soon as it was
            // planned (2026-11-22: a field's tilled cell as the goal, the
            // same one-step leg planned every frame for five minutes): the
            // straight walk takes over, as when no plan is found.
            let empty_leg = !arrived && s.now - run.made < 1.0;
            self.plan = Some(run);
            if empty_leg {
                self.plan = None;
                return None;
            }
            return if arrived { None } else { Some(Walked::Going) };
        };
        let records = s.fine.set.finest_records();
        let centre = |c: usize| Vec3::from_slice(&records[c].direction_height[..3]).normalize();
        let solid_dig = step
            .digs
            .iter()
            .copied()
            .find(|&(c, l)| matches!(ground.block(c, l), path::Block::Dig(_)));
        // A block out of reach: walked toward first (a step behind, or the
        // walker short of where the plan began).
        if let Some((c, l)) = solid_dig {
            let at = centre(c) * (planet_radius() + pbd_core::column::layer_altitude(l) + 0.5);
            if at.distance(s.eye) > 3.5 {
                let to = tangent(at - s.feet, s.up);
                // Held short of it by a block between (design 6): the block
                // the level look meets on the way, dug with its own tool.
                let between = (self.stuck_s > 1.5)
                    .then(|| self.aimed_cell(s))
                    .flatten()
                    .filter(|&cl| cl != (records[c].key(), l))
                    .and_then(|cl| digging::material_of(s.fine, s.save, cl).map(|m| (cl, m)))
                    .filter(|(cl, m)| {
                        m != &Material::Air
                            && !m.is_water()
                            && !m.is_lamp()
                            && pbd_core::station::station_of(*m).is_none()
                            && !digging::under_standing_tree(
                                s.fine,
                                s.save,
                                s.gather.0.axe_logs,
                                *cl,
                            )
                    });
                match between {
                    Some(((key, layer), material)) if run.dig_since <= 12.0 => {
                        if !self.fetch_tool(s, out, Self::tool_for(material)) {
                            self.steer(s, out, to, 0.0);
                            out.lmb = true;
                        }
                        run.dig_since += s.dt;
                        run.step_since = s.now;
                        if (run.dig_since % 2.0) < s.dt {
                            info!(
                                "showcase: plan: digging {material:?} at {key}/{layer}, between the walker and the planned dig"
                            );
                        }
                    }
                    Some(_) => {
                        info!(
                            "showcase: plan: the block between will not come out; planning round it"
                        );
                        self.plan_avoid.push(c);
                        self.plan = None;
                        return Some(Walked::Going);
                    }
                    None => {
                        run.dig_since = 0.0;
                        self.steer(s, out, to, if self.stuck_s > 1.5 { 0.0 } else { -0.12 });
                        out.held.insert(KeyCode::KeyW);
                    }
                }
                self.plan = Some(run);
                return Some(Walked::Going);
            }
        }
        if solid_dig.is_none()
            && step
                .digs
                .iter()
                .any(|&(c, l)| matches!(ground.block(c, l), path::Block::Dig(_)))
        {
            self.plan = Some(run);
            return Some(Walked::Going);
        }
        if let Some((cell, layer)) = solid_dig {
            let key = records[cell].key();
            let planned =
                digging::material_of(s.fine, s.save, (key, layer)).unwrap_or(Material::Soil);
            // A block in front of the planned one, met by the look for a
            // second: it is in the way, and dug first with its own tool
            // (seen 2026-11-20: stone in front of the planned stone).
            let blocker = self
                .aimed_cell(s)
                .filter(|&c| c != (key, layer) && run.dig_since > 1.0)
                .and_then(|c| digging::material_of(s.fine, s.save, c))
                .filter(|m| {
                    m != &Material::Air
                        && !m.is_water()
                        && !m.is_lamp()
                        && pbd_core::station::station_of(*m).is_none()
                });
            // In the way and not to be dug (a standing tree's ground, "Cut
            // down the tree first"), or held on past any break time: round it
            // (2026-11-21: the walk to the mark held on a rooted block).
            let rooted = self.aimed_cell(s).is_some_and(|c| {
                c != (key, layer)
                    && digging::under_standing_tree(s.fine, s.save, s.gather.0.axe_logs, c)
            });
            if (rooted && run.dig_since > 1.0) || run.dig_since > 12.0 {
                info!(
                    "showcase: plan: {key}/{layer} will not come out ({}); planning round it",
                    if rooted {
                        "a tree's ground in the way"
                    } else {
                        "held too long"
                    }
                );
                self.plan_avoid.push(cell);
                self.plan = None;
                return Some(Walked::Going);
            }
            let material = blocker.unwrap_or(planned);
            let want = Self::tool_for(material);
            if self.fetch_tool(s, out, want) {
                self.plan = Some(run);
                return Some(Walked::Going);
            }
            let at =
                centre(cell) * (planet_radius() + pbd_core::column::layer_altitude(layer) + 0.5);
            let aimed = self.aim_at(s, out, at);
            let on = self.aimed_cell(s) == Some((key, layer)) || blocker.is_some();
            out.lmb = on && (aimed || self.lmb_down || blocker.is_some());
            run.dig_since += s.dt;
            run.step_since = s.now;
            if (run.dig_since % 2.0) < s.dt {
                info!("showcase: plan: digging {material:?} at {key}/{layer} (on {on})");
            }
            self.plan = Some(run);
            return Some(Walked::Going);
        }
        run.dig_since = 0.0;
        let target =
            centre(step.cell) * (planet_radius() + pbd_core::column::layer_altitude(step.layer));
        let to = tangent(target - s.feet, s.up);
        // More than a cell off (the feet on the far side of their own cell):
        // to the middle of the cell first, so the walk does not cut a corner
        // of a taller neighbour.
        let to_middle = tangent(
            centre(here) * planet_radius() - s.feet.normalize_or(s.up) * planet_radius(),
            s.up,
        );
        let to = if to.length() > 3.2 && to_middle.length() > 1.2 {
            to_middle
        } else {
            to
        };
        let to = if to.length() < 0.2 { s.heading } else { to };
        self.steer(s, out, to, -0.12);
        let yaw = signed_angle(s.heading, to.normalize_or(s.heading), s.up);
        if yaw.abs() < 0.7 {
            out.held.insert(KeyCode::KeyW);
        }
        if step.layer > feet
            && (to.length() < 3.0 || self.stuck_s > 0.5)
            && (s.now % 0.6) < s.dt * 1.5
        {
            out.taps.push(KeyCode::Space);
        }
        if self.stuck_s > 3.0 && step.cell != goal_cell {
            info!(
                "showcase: plan: held short of {} for {:.1} s; planning round it",
                step.cell, self.stuck_s
            );
            self.plan_avoid.push(step.cell);
            self.stuck_s = 0.0;
            self.plan = None;
            return Some(Walked::Going);
        }
        if (s.now % 2.0) < s.dt {
            info!(
                "showcase: plan: walking to {}/{} {:.1} m off, yaw {yaw:.2}, feet {feet}, stuck {:.1} s, W {}",
                step.cell,
                step.layer,
                to.length(),
                self.stuck_s,
                out.held.contains(&KeyCode::KeyW)
            );
        }
        self.plan = Some(run);
        Some(Walked::Going)
    }

    /// Walk the hex route to `point` (`mission-playthrough` 3.7): planned
    /// cell by cell on the live ground under the walker's own step rule,
    /// keeping to dry ground, round standing trees, the bot's own pits and
    /// the stations; planned again when the goal moves, the route runs out
    /// or the feet stop getting anywhere. `None` when no route is found, and
    /// the straight walk takes over.
    fn follow_route(&mut self, s: &Sight, out: &mut Intent, point: Vec3) -> Option<Walked> {
        use pbd_app::river_walk::{HexRoute, moved_in_last_second};
        let moved = moved_in_last_second(&self.trail);
        let stuck = moved.is_some_and(|m| m < 0.6)
            && self
                .route
                .as_ref()
                .is_some_and(|(_, _, at)| s.now - at > 1.5);
        if stuck && let Some((route, _, _)) = &self.route {
            // The cell it could not get into: round it next time.
            let next = route.cells[route.next];
            info!(
                "showcase: route blocked at a cell {:.1} m off; planning round it",
                tangent(
                    next * planet_radius() - s.feet.normalize_or(s.up) * planet_radius(),
                    s.up
                )
                .length()
            );
            self.route_block.push(next);
            self.blocked_here += 1;
            if self.route_block.len() > 24 {
                self.route_block.remove(0);
            }
            out.taps.push(KeyCode::Space);
        }
        // A route that has reached the target's own cell is done: the last
        // metre is walked straight at the target, never planned again.
        let in_last = |route: &HexRoute| route.next + 1 >= route.cells.len();
        let replan = stuck
            || self.route.as_ref().is_none_or(|(route, goal, at)| {
                goal.distance(point) > 1.5
                    || (in_last(route)
                        && tangent(point - s.feet, s.up).length() > 4.0
                        && s.now - at > 0.5)
            });
        if replan
            && self
                .route
                .as_ref()
                .is_none_or(|(_, _, at)| s.now - at > 0.5)
            && self.route_failed_at.is_none_or(|at| s.now - at > 1.0)
        {
            let records = s.fine.set.finest_records();
            let holes = self.holes.clone();
            let block = self.route_block.clone();
            let axe_logs = s.gather.0.axe_logs;
            let goal_dir = point.normalize_or(s.up);
            let avoid = |d: Vec3| {
                if d.dot(goal_dir) > 1.0 - 1e-9 {
                    return false;
                }
                if block
                    .iter()
                    .any(|b| b.dot(d) > 1.0 - (0.4 / planet_radius()).powi(2))
                {
                    return true;
                }
                let Some(r) = s.contact.finest_cell(d).and_then(|i| records.get(i)) else {
                    return false;
                };
                let top = d * (planet_radius() + r.direction_height[3]);
                if holes.iter().any(|h| h.distance(top) < 1.2) {
                    return true;
                }
                let key = r.key();
                if s.save
                    .edits
                    .for_cell(key)
                    .iter()
                    .any(|&(_, m)| pbd_core::station::station_of(m).is_some())
                {
                    return true;
                }
                pbd_core::column::layer_at(r.direction_height[3] - 0.5).is_some_and(|layer| {
                    digging::under_standing_tree(s.fine, s.save, axe_logs, (key, layer))
                })
            };
            let started = std::time::Instant::now();
            let planned = HexRoute::plan_where(
                s.feet.normalize_or(s.up),
                goal_dir,
                Some(s.contact),
                true,
                &avoid,
            );
            let took_ms = started.elapsed().as_secs_f32() * 1000.0;
            if took_ms > 8.0 {
                info!("showcase: ROUTE_TIME {took_ms:.1} ms");
            }
            match planned {
                Some(route) => {
                    if self
                        .route
                        .as_ref()
                        .is_none_or(|(_, goal, _)| goal.distance(point) > 1.5)
                    {
                        self.blocked_here = 0;
                    }
                    self.route = Some((route, point, s.now));
                    self.route_failed_at = None;
                }
                None => {
                    self.route = None;
                    self.route_failed_at = Some(s.now);
                    return None;
                }
            }
        }
        let (route, _, _) = self.route.as_mut()?;
        let aim = route.aim(s.feet);
        let rise = route.rise_ahead();
        let left = route.left_m();
        let at = aim * (planet_radius() + route.heights[route.next].max(0.0));
        // On the last cell, or with the cell's middle underfoot: straight at
        // the target itself, not at a cell's middle the target is beside.
        let cell = tangent(at - s.feet, s.up);
        let to = if in_last(route) || cell.length() < 0.6 {
            tangent(point - s.feet, s.up)
        } else {
            cell
        };
        // Nothing to turn toward right under the feet: keep the heading.
        let to = if to.length() < 0.3 { s.heading } else { to };
        self.steer(s, out, to, -0.12);
        let yaw = signed_angle(s.heading, to.normalize_or(s.heading), s.up);
        if yaw.abs() < 0.7 {
            out.held.insert(KeyCode::KeyW);
            if left > 18.0 {
                out.held.insert(KeyCode::ShiftLeft);
            }
        }
        // A two-layer rise ahead, close: jump it.
        if rise > 0.6 && to.length() < 2.2 {
            out.taps.push(KeyCode::Space);
        }
        // A blocked step is planned round; four on the way to one target
        // and it is out of reach.
        if stuck && self.blocked_here >= 4 {
            self.blocked_here = 0;
            return Some(Walked::Stuck);
        }
        Some(Walked::Going)
    }

    /// Dig a way through toward `point`: face it, take the shovel for soil
    /// or sand and the pickaxe for stone, rock and ore (G and the wheel, as
    /// a player picks a tool), cut the blocks at head and feet in the cell
    /// ahead, step in; once moving again, put the act's own tool back.
    /// Whether it is still at it.
    fn dig_through(&mut self, s: &Sight, out: &mut Intent, point: Vec3) -> bool {
        let th = *self.through.get_or_insert_with(|| {
            info!("showcase: no headway for 4 s; digging through toward the goal");
            Through {
                was: s.tools.held(),
                fetching: None,
                fetch_s: 0.0,
                since: s.now,
                block_s: 0.0,
            }
        });
        let mut th = th;
        // Fetching a tool: G held, the wheel turned until the picker shows it.
        if let Some(want) = th.fetching {
            th.fetch_s += s.dt;
            if s.tools.held() == want || th.fetch_s > 6.0 {
                th.fetching = None;
            } else {
                out.held.insert(KeyCode::KeyG);
                if s.picking && s.picker != want && (th.fetch_s % 0.25) < s.dt {
                    out.wheel = 1;
                }
                if s.picking && s.picker == want {
                    // Let G go: the picked tool comes to hand.
                    out.held.remove(&KeyCode::KeyG);
                }
            }
            self.through = Some(th);
            return true;
        }
        let records = s.fine.set.finest_records();
        let Some(c) = s.contact.finest_cell(s.up) else {
            self.through = Some(th);
            return true;
        };
        let altitude = s.feet.length() - planet_radius();
        let Some(feet_layer) = pbd_core::column::layer_at(altitude + 0.2) else {
            self.through = None;
            return false;
        };
        let dir = tangent(point - s.feet, s.up).normalize_or(s.heading);
        let nb = &s.fine.set.finest_neighbors;
        let centre_of = |i: usize| Vec3::from_slice(&records[i].direction_height[..3]).normalize();
        let here = centre_of(c);
        let next = nb[c][..records[c].degree()]
            .iter()
            .map(|&n| n as usize)
            .max_by(|&a, &b| {
                let da = tangent(centre_of(a) - here, s.up)
                    .normalize_or_zero()
                    .dot(dir);
                let db = tangent(centre_of(b) - here, s.up)
                    .normalize_or_zero()
                    .dot(dir);
                da.total_cmp(&db)
            });
        let Some(next) = next else {
            self.through = Some(th);
            return true;
        };
        let key = records[next].key();
        let solid = |layer: usize| {
            digging::material_of(s.fine, s.save, (key, layer))
                .filter(|m| m != &Material::Air && !m.is_water() && !m.is_lamp())
        };
        // Up to a goal well over the feet (a bench up a bluff): steps cut up
        // the face, the block at the feet left as the step and the two over
        // it cleared, climbed by auto step; else straight on at feet and head.
        let rise = (point - s.feet).dot(s.up);
        let climbing = rise > 1.5;
        let layers = if climbing {
            feet_layer + 1..=feet_layer + 2
        } else {
            feet_layer..=feet_layer + 1
        };
        let block = layers.rev().find_map(|l| solid(l).map(|m| (l, m)));
        // A station in the way is the player's own: never dug through.
        if block.is_some_and(|(_, m)| pbd_core::station::station_of(m).is_some()) {
            self.through = None;
            self.route = None;
            return false;
        }
        // The planned cell clear but the walker held: the block the look
        // meets at the feet or the head is what holds it (a corner of another
        // cell); that is dug, with its own tool.
        if block.is_none() && self.stuck_s > 1.0 {
            let looked = self
                .aimed_cell(s)
                .filter(|(_, l)| (feet_layer..=feet_layer + 1).contains(l))
                .and_then(|c| digging::material_of(s.fine, s.save, c))
                .filter(|m| {
                    m != &Material::Air
                        && !m.is_water()
                        && !m.is_lamp()
                        && pbd_core::station::station_of(*m).is_none()
                });
            if let Some(material) = looked {
                let want = if matches!(material, Material::Stone | Material::Rock | Material::Ore) {
                    Some(Tool::Pickaxe)
                } else {
                    Some(Tool::Shovel)
                };
                if want.is_some_and(|t| s.tools.tools().contains(&t)) && s.tools.held() != want {
                    th.fetching = Some(want);
                    th.fetch_s = 0.0;
                } else {
                    out.lmb = true;
                    th.block_s += s.dt;
                    if th.block_s > 10.0 {
                        out.taps.push(KeyCode::Space);
                        th.block_s = 0.0;
                    }
                }
                if (s.now % 2.0) < s.dt {
                    info!("showcase: through: the look meets {material:?}; digging it");
                }
                self.through = Some(th);
                return true;
            }
        }
        match block {
            Some((layer, material)) => {
                let at = centre_of(next)
                    * (planet_radius() + pbd_core::column::layer_altitude(layer) + 0.5);
                let aimed = self.aim_at(s, out, at);
                // What the look actually meets at the feet or the head: dug
                // with its own tool (seen 2026-11-20: the planned block was
                // grass, the look met stone in front of it, and the bot stood
                // with a shovel pressing nothing for minutes).
                let hit = self
                    .aimed_cell(s)
                    .filter(|(_, l)| (feet_layer..=feet_layer + 2).contains(l));
                let hit_material = hit
                    .and_then(|c| digging::material_of(s.fine, s.save, c))
                    .filter(|m| {
                        m != &Material::Air
                            && !m.is_water()
                            && !m.is_lamp()
                            && pbd_core::station::station_of(*m).is_none()
                    });
                let material = hit_material.unwrap_or(material);
                let want = if matches!(material, Material::Stone | Material::Rock | Material::Ore) {
                    Some(Tool::Pickaxe)
                } else {
                    Some(Tool::Shovel)
                };
                let owned = want.is_some_and(|t| s.tools.tools().contains(&t));
                if owned && s.tools.held() != want {
                    th.fetching = Some(want);
                    th.fetch_s = 0.0;
                    self.through = Some(th);
                    return true;
                }
                // The look held on a block in front of the planned one for a
                // second: that block is in the way, and is dug first.
                let on = hit.is_some_and(|(k, l)| k == key && l == layer)
                    || (hit_material.is_some() && (aimed || th.block_s > 1.0));
                if (th.block_s % 2.0) < s.dt {
                    info!(
                        "showcase: through: planned {key}/{layer} {:?}, feet {feet_layer}, aimed {aimed} at {:?} {hit_material:?}, want {want:?}, held {:?}, on {on}, climbing {climbing}",
                        solid(layer),
                        self.aimed_cell(s),
                        s.tools.held()
                    );
                }
                out.lmb = on && (aimed || self.lmb_down || th.block_s > 1.0);
                th.block_s += s.dt;
                if th.block_s > 10.0 {
                    // It will not break: jump and try again later.
                    out.taps.push(KeyCode::Space);
                    th.block_s = 0.0;
                }
            }
            None => {
                // Clear ahead: step through.
                th.block_s = 0.0;
                out.held.insert(KeyCode::KeyW);
                self.steer(s, out, dir, -0.2);
                if self.stuck_s == 0.0 || s.now - th.since > 40.0 {
                    // Moving again (or it has tried long enough): the act's
                    // own tool back in hand, and on with the walk.
                    if s.tools.held() != th.was
                        && th.was.is_some_and(|t| s.tools.tools().contains(&t))
                    {
                        th.fetching = Some(th.was);
                        th.fetch_s = 0.0;
                        th.since = s.now - 41.0;
                        self.through = Some(th);
                        return true;
                    }
                    self.through = None;
                    self.route = None;
                    return false;
                }
            }
        }
        self.through = Some(th);
        true
    }

    /// Have `want` in hand, fetched by G and the wheel as a player picks a
    /// tool. Whether it is still fetching (the act waits for it).
    fn fetch_tool(&mut self, s: &Sight, out: &mut Intent, want: Option<Tool>) -> bool {
        // No pickaxe: the shovel still breaks stone, slowly, where bare
        // hands break none (2026-11-21: in a stone shaft with no pickaxe,
        // digging by hand for a quarter of an hour).
        let want = match want {
            Some(Tool::Pickaxe)
                if !s.tools.tools().contains(&Tool::Pickaxe)
                    && s.tools.tools().contains(&Tool::Shovel) =>
            {
                Some(Tool::Shovel)
            }
            w => w,
        };
        if s.tools.held() == want || want.is_some_and(|t| !s.tools.tools().contains(&t)) {
            self.fetching = None;
            return false;
        }
        let (_, since) = self.fetching.get_or_insert((want, 0.0));
        *since += s.dt;
        if *since > 6.0 {
            self.fetching = None;
            return false;
        }
        out.held.insert(KeyCode::KeyG);
        if s.picking && s.picker != want && (*since % 0.25) < s.dt {
            out.wheel = 1;
        }
        if s.picking && s.picker == want {
            out.held.remove(&KeyCode::KeyG);
        }
        true
    }

    /// The tool that cuts a block fastest: the shovel for earth, the
    /// pickaxe for stone, rock and ore.
    fn tool_for(material: Material) -> Option<Tool> {
        Some(Tool::for_material(material))
    }

    /// Trapped: in a pit, or the feet more than `TRAPPED_BELOW_M` under the
    /// generated ground (a trench or a hole of its own digging).
    fn trapped(&self, s: &Sight) -> bool {
        below_ground(surface_height(s.up), s.feet.length() - planet_radius()) || self.in_pit(s)
    }

    /// Whether the ground all round stands well over the feet: a pit.
    fn in_pit(&self, s: &Sight) -> bool {
        let ground = s.eye.length() - planet_radius() - pbd_app::walking::EYE_HEIGHT;
        let east = Vec3::Y.cross(s.up).normalize_or(Vec3::X);
        let north = s.up.cross(east);
        let records = s.fine.set.finest_records();
        (0..6)
            .filter(|k| {
                let a = *k as f32 / 6.0 * std::f32::consts::TAU;
                let d = (s.feet + (east * a.cos() + north * a.sin()) * 2.6).normalize();
                s.contact
                    .finest_cell(d)
                    .and_then(|i| records.get(i))
                    .is_some_and(|r| r.direction_height[3] - ground > 1.3)
            })
            .count()
            >= 5
    }

    /// One step of climbing out of a pit: dirt in hand, look down, jump,
    /// and set the block under the feet at the jump's top.
    fn climb(&mut self, s: &Sight, out: &mut Intent) {
        if self.climb_s == 0.0 {
            info!("showcase: climbing out of a pit");
        }
        self.climb_s += s.dt;
        // Building up has not lifted it (a roof over the hole, or no room
        // to jump): dig a step out instead, ahead and a little up, and walk
        // into it, as a player cuts stairs.
        let cycle = self.climb_s % 14.0;
        if cycle > 7.0 {
            if cycle - s.dt <= 7.0 {
                info!("showcase: cutting steps out of a pit");
            }
            // Ahead and up, then straight up half the time: a block over
            // the head stops the build ("No room above", 2026-11-30).
            let pitch = if cycle > 10.5 { 1.45 } else { 0.25 };
            self.steer(s, out, s.heading, pitch);
            out.lmb = true;
            out.held.insert(KeyCode::KeyW);
            if (cycle % 1.0) < s.dt * 1.5 {
                out.taps.push(KeyCode::Space);
            }
            return;
        }
        // Any of the ground's own blocks: stone too (run 9: the landing's
        // pillar on a beach had 4 sand and 7 stone, and stood 0 m up).
        let junk = junk_block;
        let dirt = (0..SLOTS).find(|&k| s.slots.get(k).is_some_and(|st| junk(st.item)));
        // A pack left open by the select, and a tool in hand (its right
        // button tills, it does not set a block): both put away first.
        if dirt.is_some() && s.screen == Screen::Pack {
            if (self.climb_s % 0.5) < s.dt * 1.5 {
                out.taps.push(KeyCode::KeyI);
            }
            return;
        }
        if dirt.is_some() && self.fetch_tool(s, out, None) {
            return;
        }
        if let Some(k) = dirt
            && s.slots.selected() != k
        {
            out.taps.push(DIGITS[k]);
            return;
        }
        // None in the hotbar, some in the pack: brought down first
        // (2026-11-30: a hole beside the fire, the hotbar's blocks used up,
        // the climb jumping with a good in hand and setting nothing).
        if dirt.is_none()
            && (SLOTS..CARRIED).any(|k| s.slots.get(k).is_some_and(|st| junk(st.item)))
        {
            let _ = self.select(s, out, &junk);
            return;
        }
        self.steer(s, out, s.heading, -1.45);
        let looking = s.pitch < -1.2;
        let t = self.climb_s % 1.0;
        if looking && t < s.dt * 1.5 {
            out.taps.push(KeyCode::Space);
        } else if looking && (0.22..0.6).contains(&t) && !self.rmb_down {
            // Through the jump's top: whichever frame the feet clear the
            // layer, the block goes under them.
            out.rmb_tap = true;
        }
    }

    /// With fewer than two free slots carried, a junk stack (sand, soil,
    /// dirt, grass) into the pack's trash, as a player clears a full pack
    /// (`drop-and-trash` design 4). Whether it is still at it.
    fn make_room(&mut self, s: &Sight, out: &mut Intent) -> bool {
        let free = (0..CARRIED).filter(|&k| s.slots.get(k).is_none()).count();
        // Junk: the ground's own blocks, any count, stored (owner,
        // 2026-11-22: "I would remove the trash icon and opt for a storage
        // system instead"; `storage-chests` design 6).
        let is_junk = |item: Item| {
            matches!(
                item,
                Item::Block(
                    Material::Sand
                        | Material::Soil
                        | Material::Dirt
                        | Material::Grass
                        | Material::DryGrass
                        | Material::JungleGrass
                        | Material::DesertSand
                        | Material::Stone
                        | Material::Rock
                )
            )
        };
        let junk = (0..CARRIED)
            .filter(|&k| s.slots.get(k).is_some_and(|st| is_junk(st.item)))
            .max_by_key(|&k| s.slots.get(k).map_or(0, |st| st.count));
        let (phase, since) = self.room;
        // A chest's making already queued: let it run.
        if phase == 0 && !self.injected.is_empty() {
            return false;
        }
        if phase == 0 && ((free >= 2 && !self.store_now) || junk.is_none()) {
            self.room_swaps = 0;
            return false;
        }
        self.room.1 += s.dt;
        let since = since + s.dt;
        // A step that never finishes starts over (and closes the pack).
        if phase != 0 && since > 20.0 {
            warn!("showcase: storing stuck at step {phase}; starting over");
            if s.screen == Screen::Pack {
                out.taps.push(KeyCode::Escape);
            }
            self.room = (0, 0.0);
            self.room_chest = None;
            return true;
        }
        let to = |bot: &mut Self, p: u32| bot.room = (p, 0.0);
        match phase {
            0 => {
                // The nearest chest of the bot's own within 60 m, else one
                // made (design 6).
                self.room_chest = self
                    .stations(s, Material::Chest)
                    .filter(|(_, _, at)| at.distance(s.feet) < 60.0);
                if self.room_chest.is_some() {
                    info!("showcase: the pack is full; junk into the chest");
                    to(self, 10);
                } else {
                    info!("showcase: the pack is full and no chest near; making one");
                    to(self, 20);
                }
            }
            10 => {
                let Some((_, _, at)) = self.room_chest else {
                    to(self, 0);
                    return true;
                };
                if self.walk_to(s, out, at, 2.2) == Walked::There {
                    to(self, 11);
                }
            }
            11 => {
                let Some((_, _, at)) = self.room_chest else {
                    to(self, 0);
                    return true;
                };
                if s.screen == Screen::Pack {
                    to(self, 13);
                    return true;
                }
                let aimed = self.aim_at(s, out, at);
                if aimed && since > 0.4 && (since % 1.5) < s.dt * 1.5 {
                    out.taps.push(KeyCode::KeyF);
                }
            }
            13 if since > 0.5 => match junk {
                Some(k) => {
                    self.room_item = s.slots.get(k).map(|st| st.item);
                    out.click = Some(Click::Cell(k));
                    out.lmb_tap = true;
                    to(self, 14);
                }
                None => to(self, 16),
            },
            14 if since > 0.4 => {
                let Some((cell, layer, _)) = self.room_chest else {
                    to(self, 16);
                    return true;
                };
                let chest = pbd_app::chests::read(s.save, cell, layer as u16);
                let held = self.room_item;
                let into = chest.slots.iter().position(|slot| match (slot, held) {
                    (None, _) => true,
                    (Some(st), Some(h)) => st.item == h && st.count < st.item.stack_limit(),
                    _ => false,
                });
                match into {
                    Some(j) => {
                        out.click = Some(Click::Cell(CARRIED + j));
                        out.lmb_tap = true;
                        to(self, if free >= 3 || self.store_now { 16 } else { 13 });
                    }
                    None => {
                        warn!("showcase: the chest is full");
                        // Put the stack back and make another chest.
                        if let Some(k) = junk {
                            out.click = Some(Click::Cell(k));
                            out.lmb_tap = true;
                        }
                        to(self, 16);
                    }
                }
            }
            16 if since > 0.4 => {
                if s.screen == Screen::Pack {
                    out.taps.push(KeyCode::Escape);
                }
                self.room_chest = None;
                self.store_now = false;
                to(self, 0);
            }
            20 => {
                // Room to make one first: a junk stack dropped (Q), as a
                // player drops; then planks, the chest at the workbench, and
                // the chest set down here.
                // One free slot is room for the chest the bench makes. No
                // chest can be made in the water or with no wood carried
                // (2026-11-22: on a reef, crafts failing over and over): a
                // junk stack is dropped instead, and that is the room.
                // Enough for a chest (8 planks) and a workbench (6), a log
                // making 4 planks.
                let planks = |g| s.slots.count(pbd_core::inventory::Item::Good(g));
                let wood =
                    planks(pbd_core::goods::Good::PLANKS) + 4 * planks(pbd_core::goods::Good::LOG);
                // A chest is made only for a `Store` act; else a junk stack
                // is dropped (Q), as a player clears a full pack (2026-11-23:
                // the nearest bench 40 m up a cliff, walked at for eight
                // minutes between pack swaps that never finished).
                let can_make = self.store_now && wood >= 14 && !feet_wet(s);
                if free >= 1 && can_make {
                    to(self, 21);
                    return true;
                }
                // A junk stack already on the hotbar: its number key brings it
                // to hand with no swap (a full pack has no room to swap one
                // in: 2026-11-22, the select looping).
                let Some(k) = (0..SLOTS)
                    .filter(|&k| s.slots.get(k).is_some_and(|st| is_junk(st.item)))
                    .max_by_key(|&k| s.slots.get(k).map_or(0, |st| st.count))
                else {
                    // No junk left anywhere (run 5: the last stack dropped,
                    // the swap then looped for minutes): the clearing is over.
                    if junk.is_none() {
                        info!("showcase: no junk left to clear");
                        if s.screen == Screen::Pack {
                            out.taps.push(KeyCode::Escape);
                        }
                        self.room = (0, 0.0);
                        self.room_swaps = 0;
                        return true;
                    }
                    // None on the hotbar: a junk stack swapped onto it from
                    // the pack first, as a player would (2026-11-22: the
                    // hotbar all fish, seeds and tools, the junk in the pack).
                    info!("showcase: no junk on the hotbar; swapping a stack onto it");
                    to(self, 30);
                    return true;
                };
                let item = s.slots.get(k).map(|st| st.item);
                match self.select(s, out, &|i| Some(i) == item) {
                    Status::Done => {
                        out.taps.push(KeyCode::KeyQ);
                        if can_make {
                            to(self, 21);
                        } else {
                            info!("showcase: no chest can be made here; dropped a junk stack");
                            self.room = (0, 0.0);
                            self.room_swaps = 0;
                            return false;
                        }
                    }
                    Status::Fail(_) => to(self, 0),
                    Status::Running => {}
                }
            }
            30 => {
                if s.screen != Screen::Pack {
                    out.taps.push(KeyCode::KeyI);
                }
                // Pack and hotbar both full: no swap can be made, so the junk
                // stack is dropped from the pack itself, picked up and let go
                // off the panels (`drop-and-trash` design 3), as a player
                // clears a full pack (2026-11-23: the swap looped for minutes,
                // "select stuck at step 11").
                let pack_full = (SLOTS..CARRIED).all(|k| s.slots.get(k).is_some());
                self.room_swaps += 1;
                to(
                    self,
                    if pack_full || self.room_swaps > 2 {
                        40
                    } else {
                        31
                    },
                );
            }
            40 if since > 0.6 => match junk {
                Some(k) => {
                    out.click = Some(Click::Cell(k));
                    out.lmb_tap = true;
                    to(self, 41);
                }
                None => to(self, 34),
            },
            41 if since > 0.4 => {
                // The pointer to the window's left edge, off both panels.
                out.pointer = Some(Vec2::new(6.0, 300.0));
                to(self, 42);
            }
            42 if since > 0.3 => {
                out.pointer = Some(Vec2::new(6.0, 300.0));
                out.click = Some(Click::Clear);
                out.lmb_tap = true;
                info!("showcase: pack and hotbar full; a junk stack dropped from the pack");
                to(self, 34);
            }
            31 if since > 0.6 => match junk {
                Some(k) => {
                    self.room_from = k;
                    out.click = Some(Click::Cell(k));
                    out.lmb_tap = true;
                    to(self, 32);
                }
                None => to(self, 34),
            },
            32 if since > 0.4 => {
                out.click = Some(Click::Cell(SLOTS - 1));
                out.lmb_tap = true;
                to(self, 33);
            }
            33 if since > 0.4 => {
                out.click = Some(Click::Cell(self.room_from));
                out.lmb_tap = true;
                to(self, 34);
            }
            34 if since > 0.4 => {
                if s.screen == Screen::Pack {
                    out.taps.push(KeyCode::Escape);
                }
                to(self, 20);
            }
            21 if since > 0.4 => {
                // A workbench near to make it at, else one made (6 planks)
                // and set down first (2026-11-22: "no Workbench placed").
                let bench_near = self
                    .stations(s, Material::Workbench)
                    .is_some_and(|(_, _, at)| at.distance(s.feet) < 40.0);
                let planks_needed = if bench_near { 8 } else { 14 };
                // Enough crafts for all of it, four planks a log (2026-11-30:
                // two crafts made 8, the bench took 6, the chest wanted 8).
                let crafts = planks_crafts(carried(s.slots, "planks"), planks_needed);
                if crafts > 0 {
                    self.injected
                        .push_back(file::Act::Craft("planks".into(), crafts));
                }
                if !bench_near {
                    self.injected
                        .push_back(file::Act::Craft("workbench".into(), 1));
                    self.injected.push_back(file::Act::Hand("hand".into()));
                    self.injected
                        .push_back(file::Act::Place("block:workbench".into()));
                }
                self.injected
                    .push_back(file::Act::Bench("wood-chest".into(), 1));
                self.injected.push_back(file::Act::Hand("hand".into()));
                self.injected
                    .push_back(file::Act::Place("block:chest".into()));
                self.room = (0, 0.0);
                return false;
            }
            _ => {}
        }
        true
    }

    /// Put an item in the selected slot: its number key, or the pack first
    /// when it is not in the hotbar. `Done` when it is in hand.
    fn select(&mut self, s: &Sight, out: &mut Intent, pick: &dyn Fn(Item) -> bool) -> Status {
        // Pack and hotbar both full, the item in the pack: room made first,
        // junk into a chest (`storage-chests` design 6), before the swap.
        let all_full = (0..CARRIED).all(|k| s.slots.get(k).is_some());
        let in_hotbar_now = (0..SLOTS).any(|k| s.slots.get(k).is_some_and(|st| pick(st.item)));
        if self.sel.0 == 0
            && self.room.0 == 0
            && all_full
            && !in_hotbar_now
            && self.make_room(s, out)
        {
            return Status::Running;
        }
        let (phase, since) = &mut self.sel;
        *since += s.dt;
        // A step that never finishes starts the move over (seen: the pack
        // held open with a stack in it and the hotbar not taking it).
        if *phase != 0 && *since > 5.0 {
            warn!(
                "showcase: select stuck at step {} (from {}, screen {:?}); starting over",
                *phase, self.sel_from, s.screen
            );
            *phase = 0;
            *since = 0.0;
        }
        let in_hotbar = (0..SLOTS).find(|&k| s.slots.get(k).is_some_and(|st| pick(st.item)));
        if *since == s.dt {
            info!(
                "showcase: select step {} (in hotbar {in_hotbar:?}, from {}, screen {:?})",
                *phase, self.sel_from, s.screen
            );
        }
        match *phase {
            0 => {
                if let Some(k) = in_hotbar {
                    if s.slots.selected() == k && s.screen == Screen::Playing {
                        *phase = 0;
                        *since = 0.0;
                        return Status::Done;
                    }
                    if s.screen == Screen::Pack {
                        out.taps.push(KeyCode::KeyI);
                    } else if *since > 0.2 {
                        out.taps.push(DIGITS[k]);
                        *since = 0.0;
                    }
                    return Status::Running;
                }
                let Some(from) =
                    (SLOTS..CARRIED).find(|&k| s.slots.get(k).is_some_and(|st| pick(st.item)))
                else {
                    return Status::Fail("not carried".into());
                };
                self.sel_from = from;
                if s.screen != Screen::Pack {
                    out.taps.push(KeyCode::KeyI);
                }
                // A full hotbar: first a stack out of it into the pack, as a
                // player makes room (a drop onto a different stack does not
                // swap).
                let full = (0..SLOTS).all(|k| s.slots.get(k).is_some());
                // Both full: a junk stack in the pack dropped off the panels
                // first, to make the room the swap needs (2026-11-23: "select
                // stuck at step 11" for minutes, no pack slot to take the
                // hotbar's stack).
                let pack_full = (SLOTS..CARRIED).all(|k| s.slots.get(k).is_some());
                *phase = if full && pack_full {
                    50
                } else if full {
                    10
                } else {
                    1
                };
                *since = 0.0;
                Status::Running
            }
            50 if *since > 0.6 => {
                let junk = |item: Item| {
                    matches!(
                        item,
                        Item::Block(
                            Material::Sand
                                | Material::Dirt
                                | Material::Grass
                                | Material::Soil
                                | Material::DryGrass
                                | Material::JungleGrass
                                | Material::DesertSand
                                | Material::Stone
                                | Material::Rock
                        )
                    )
                };
                let Some(k) = (SLOTS..CARRIED).filter(|&k| k != self.sel_from).find(|&k| {
                    s.slots
                        .get(k)
                        .is_some_and(|st| junk(st.item) && !pick(st.item))
                }) else {
                    return Status::Fail("pack and hotbar full, no junk to drop".into());
                };
                out.click = Some(Click::Cell(k));
                out.lmb_tap = true;
                *phase = 51;
                *since = 0.0;
                Status::Running
            }
            51 if *since > 0.4 => {
                out.pointer = Some(Vec2::new(6.0, 300.0));
                *phase = 52;
                *since = 0.0;
                Status::Running
            }
            52 if *since > 0.3 => {
                out.pointer = Some(Vec2::new(6.0, 300.0));
                out.click = Some(Click::Clear);
                out.lmb_tap = true;
                info!("showcase: pack and hotbar full; a junk stack dropped to make room");
                *phase = 1;
                *since = 0.0;
                Status::Running
            }
            10 if *since > 0.6 => {
                // The ground's own blocks, dug on the way; stone last (it
                // builds the way up out of a hole). 2026-11-22: the seed for
                // the chili never came to hand, the pack full and its only
                // blocks dry grass and stone, neither counted as junk.
                let junk = [
                    Item::Block(Material::Sand),
                    Item::Block(Material::Dirt),
                    Item::Block(Material::Grass),
                    Item::Block(Material::Soil),
                    Item::Block(Material::DryGrass),
                    Item::Block(Material::JungleGrass),
                    Item::Block(Material::DesertSand),
                    Item::Block(Material::Stone),
                ];
                let junk_at = junk.iter().find_map(|j| {
                    (0..SLOTS).find(|&k| s.slots.get(k).is_some_and(|st| st.item == *j))
                });
                // Pack and hotbar both full (2026-11-21: a forge made with
                // nowhere to go): the stack taken out is trashed, so it must
                // be one to spare: junk, or a block carried twice over.
                let spare_at = junk_at.or_else(|| {
                    (0..SLOTS).find(|&k| {
                        s.slots.get(k).is_some_and(|st| {
                            matches!(st.item, Item::Block(_))
                                && (0..CARRIED).any(|o| {
                                    o != k && s.slots.get(o).is_some_and(|ot| ot.item == st.item)
                                })
                        })
                    })
                });
                let pack_full = (SLOTS..CARRIED).all(|k| s.slots.get(k).is_some());
                self.sel_trash = pack_full && spare_at.is_some();
                let out_of = if pack_full {
                    spare_at.unwrap_or(SLOTS - 1)
                } else {
                    junk_at.unwrap_or(SLOTS - 1)
                };
                out.click = Some(Click::Cell(out_of));
                out.lmb_tap = true;
                *phase = 11;
                *since = 0.0;
                Status::Running
            }
            11 if *since > 0.5 => {
                let Some(into) = (SLOTS..CARRIED).find(|&k| s.slots.get(k).is_none()) else {
                    if self.sel_trash {
                        // storage-chests 2.1: the bot stores in a chest. The
                        // trash is gone; until then this clicks nothing.
                        info!("showcase: pack and hotbar full; no trash to clear it");
                        self.sel_trash = false;
                        *phase = 1;
                        *since = 0.0;
                        return Status::Running;
                    }
                    return Status::Fail("the pack is full".into());
                };
                out.click = Some(Click::Cell(into));
                out.lmb_tap = true;
                *phase = 1;
                *since = 0.0;
                Status::Running
            }
            1 if *since > 0.6 => {
                out.click = Some(Click::Cell(self.sel_from));
                out.lmb_tap = true;
                *phase = 2;
                *since = 0.0;
                Status::Running
            }
            2 if *since > 0.5 => {
                // Onto a hotbar slot holding the kit's least used block.
                let junk = [
                    Item::Block(Material::Sand),
                    Item::Block(Material::Candle),
                    Item::Block(Material::Brazier),
                    Item::Block(Material::LanternHanging),
                    Item::Block(Material::LanternWall),
                    Item::Block(Material::Dirt),
                ];
                let to = (0..SLOTS)
                    .find(|&k| s.slots.get(k).is_none())
                    .or_else(|| {
                        junk.iter().find_map(|j| {
                            (0..SLOTS).find(|&k| s.slots.get(k).is_some_and(|st| st.item == *j))
                        })
                    })
                    .unwrap_or(SLOTS - 1);
                out.click = Some(Click::Cell(to));
                out.lmb_tap = true;
                *phase = 3;
                *since = 0.0;
                Status::Running
            }
            3 if *since > 0.6 => {
                if s.screen == Screen::Pack {
                    out.taps.push(KeyCode::KeyI);
                }
                *phase = 0;
                *since = 0.0;
                Status::Running
            }
            _ => Status::Running,
        }
    }

    /// Grassy cells near the feet, between two distances, not used yet.
    fn fresh_cells(&mut self, s: &Sight, near: f32, far: f32) -> Vec<(u32, Vec3, f32)> {
        let toward = s.feet.normalize_or(Vec3::Y);
        let cos = (far / planet_radius()).cos();
        let mut out = Vec::new();
        // MEASUREMENT (`mission-playthrough` 5.4): why cells are refused.
        let mut why = [0u32; 8];
        let mut seen: Vec<(u32, f32)> = Vec::new();
        // Not beside a station: a hole there is a hole the bot must stand
        // in to use it.
        let stations: Vec<u32> = s
            .save
            .edits
            .all()
            .into_iter()
            .filter(|e| pbd_core::station::station_of(e.material).is_some())
            .map(|e| e.cell)
            .collect();
        let stations: Vec<Vec3> = stations
            .into_iter()
            .filter_map(|k| self.top_of(s, k))
            .collect();
        // In a pit: the feet a metre or more under the generated ground.
        let in_pit = surface_height(s.up) - (s.feet.length() - planet_radius()) > 0.8;
        for r in s.fine.set.finest_records() {
            let d = Vec3::from_slice(&r.direction_height[..3]);
            let Some(d) = d.try_normalize() else { continue };
            if d.dot(toward) < cos {
                continue;
            }
            let key = r.key();
            let material = r.metadata[1] & 0xff;
            // Earth a spade takes: soil, grass of any kind, sand and dirt
            // (bait worms come out of a beach's sand), and a desert's sand
            // (29: tillable, the only ground a desert has; left out, no
            // desert cell was ever dug, 2026-11-22), down to just over the
            // water's edge.
            // The record's material can say water over grass (2026-11-22: a
            // whole field of "4" at 60 m, green in the game): the top block
            // is asked of the ground as the game's own dig and till ask it.
            let real_top = pbd_core::column::layer_at(r.direction_height[3] - 0.5)
                .and_then(|layer| digging::material_of(s.fine, s.save, (key, layer)));
            let earth = matches!(material, 2 | 3 | 6 | 7 | 8 | 11 | 29)
                || real_top.is_some_and(pbd_core::farming::tillable);
            if !earth || r.direction_height[3] < 1.2 {
                why[0] += 1;
                if seen.len() < 6 {
                    seen.push((material, r.direction_height[3]));
                }
                continue;
            }
            if pbd_core::flora::grows_tree(
                    &pbd_app::planet::terrain_config().trees,
                    r.spare[0],
                    r.metadata[1],
                )
                || self.used.contains(&key)
                // Edited ground is left alone, except for a field in a
                // sought climate: there the dug floor is tilled too, when its
                // top is earth with open air over it.
                || (!s.save.edits.for_cell(key).is_empty()
                    && (self.climate.is_none() || !self.tillable_now(s, key)))
            {
                why[1] += 1;
                continue;
            }
            // Never a cell by the water: a hole there floods, and the bot
            // ends under the sea (seen 2026-11-20). Every earth gives bait,
            // so nothing is lost (owner, 2026-11-20: "all dirt blocks
            // should have a chance to get bait").
            if pbd_core::column::layer_at(r.direction_height[3] - 0.5)
                .is_some_and(|layer| digging::by_water(s.fine, s.save, &s.gather.0, (key, layer)))
            {
                why[2] += 1;
                continue;
            }
            // Digging for bait: earth by a river or the sea, as the game's
            // own bait rule has it (`dig-fixes` 2).
            if self.want_wet
                && !pbd_core::column::layer_at(r.direction_height[3] - 0.5).is_some_and(|layer| {
                    digging::by_water(s.fine, s.save, &s.gather.0, (key, layer))
                })
            {
                continue;
            }
            // Not a standing tree's ground, by the game's own rule ("Cut
            // down the tree first": 2026-11-22, ten minutes in a jungle on
            // cells the tree-growth test passed).
            if pbd_core::column::layer_at(r.direction_height[3] - 0.5).is_some_and(|layer| {
                digging::under_standing_tree(s.fine, s.save, s.gather.0.axe_logs, (key, layer))
            }) {
                why[3] += 1;
                continue;
            }
            // The ground as it is: a dug cell's floor, not the generated top
            // metres over it (the rise test refused every pit floor).
            let top = if s.save.edits.for_cell(key).is_empty() {
                d * (planet_radius() + r.direction_height[3])
            } else {
                self.top_of(s, key)
                    .unwrap_or(d * (planet_radius() + r.direction_height[3]))
            };
            // Sown where it grows: the climate a seek went for, by the
            // game's rule for the cell at its ground's real layer, as the
            // sowing asks it (2026-11-22: fields 23 and 37 m off a desert
            // home refused every chili; then, read at the record's stored
            // height, two cells in three refused round a hot home).
            if let Some(want) = self.climate
                && pbd_core::column::layer_at(top.length() - planet_radius() - 0.5)
                    .and_then(|layer| super::farm::climate_at(s.fine, key, layer))
                    != Some(want)
            {
                why[4] += 1;
                continue;
            }
            let dist = tangent(top - s.feet, s.up).length();
            let rise = (top - s.feet).dot(s.up);
            if dist < near
                || dist > far
                // A rise matters only within reach: further off, the route
                // walks up to it. From the floor of its own pit the walls
                // are in reach up to head height, and are dug, which also
                // opens the way out (2026-11-29: boxed in a trench for 7
                // minutes, every wall refused as a 1.6 m rise and every
                // roam out of it blocked by its own holes).
                || (dist < 6.0 && rise.abs() > if in_pit { 2.6 } else { 1.6 })
                || stations.iter().any(|st| st.distance(top) < 4.5)
            {
                why[5] += 1;
                continue;
            }
            // Not at the water's edge, where a roam ends in the sea.
            let east = Vec3::Y.cross(d).normalize_or(Vec3::X);
            let north = d.cross(east);
            let wet = [east, -east, north, -north]
                .iter()
                .any(|o| surface_height((top + *o * 3.5).normalize()) < 0.3);
            if wet {
                why[6] += 1;
                continue;
            }
            out.push((key, top, dist));
        }
        if self.climate.is_some() && out.is_empty() && (s.now % 3.0) < s.dt {
            info!(
                "showcase: fresh ground {near}..{far} m: none; refused for material {}, a tree grows, used or edited {}, water {}, a tree {}, climate {}, distance or rise {}, the shore {}",
                why[0], why[1], why[2], why[3], why[4], why[5], why[6]
            );
            info!("showcase: fresh ground: refused materials and heights {seen:?}");
        }
        out
    }

    /// The fresh cell ahead most nearly along the heading.
    fn cell_ahead(&mut self, s: &Sight, near: f32, far: f32) -> Option<(u32, Vec3)> {
        let cells = self.fresh_cells(s, near, far);
        cells
            .into_iter()
            .map(|(k, top, _)| {
                let a = signed_angle(s.heading, tangent(top - s.feet, s.up), s.up).abs();
                (k, top, a)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(k, top, _)| (k, top))
    }

    /// Never a dig stroke at the ground round a placed station (survival
    /// bot run 8: the bot dug itself into holes beside two campfires, then
    /// the block under one): any cell whose hit lies within
    /// [`STATION_SPARE_M`] of a campfire, workbench or forge, at or below
    /// its top, is left alone. The station's own cell is not spared (a far
    /// campfire's stones are picked up), nor a strike at a creature.
    fn spare_stations(&mut self, s: &Sight, out: &mut Intent) {
        if !(out.lmb || out.lmb_tap) || out.strike {
            return;
        }
        let Some(target) = s.aim else {
            return;
        };
        let hit = s.eye + s.look * target.distance;
        let aimed = (target.dig.cell, target.dig.layer);
        let mut spare = None;
        for edit in s.save.edits.all() {
            if !matches!(
                edit.material,
                Material::Campfire | Material::Workbench | Material::Forge
            ) {
                continue;
            }
            if aimed == (edit.cell, usize::from(edit.layer)) {
                return;
            }
            let Some(top) = self.top_of(s, edit.cell) else {
                continue;
            };
            let at = top.normalize()
                * (planet_radius() + pbd_core::column::layer_altitude(usize::from(edit.layer)));
            if station_spares(at, hit, s.up) {
                spare = Some(edit.material);
            }
        }
        if let Some(m) = spare {
            out.lmb = false;
            out.lmb_tap = false;
            if s.now - self.spare_logged > 5.0 {
                self.spare_logged = s.now;
                info!(
                    "showcase: not digging cell {} layer {} beside the {m:?}",
                    aimed.0, aimed.1
                );
            }
        }
    }

    fn aimed_cell(&self, s: &Sight) -> Option<(u32, usize)> {
        s.aim.map(|t| (t.dig.cell, t.dig.layer))
    }

    fn stations(&mut self, s: &Sight, material: Material) -> Option<(u32, usize, Vec3)> {
        let mut best: Option<(u32, usize, Vec3, f32)> = None;
        for edit in s.save.edits.all() {
            if edit.material != material {
                continue;
            }
            let Some(top) = self.top_of(s, edit.cell) else {
                continue;
            };
            let at = top.normalize()
                * (planet_radius()
                    + pbd_core::column::layer_altitude(usize::from(edit.layer))
                    + 0.5);
            let d = at.distance(s.feet);
            if best.is_none_or(|b| d < b.3) {
                best = Some((edit.cell, usize::from(edit.layer), at, d));
            }
        }
        best.map(|(c, l, at, _)| (c, l, at))
    }

    /// Walk on to fresh ground: the nearest grassy cell a few metres off
    /// whose straight way passes no hole the bot dug, so it never steps
    /// into its own pits.
    fn roam(&mut self, s: &Sight, out: &mut Intent) {
        if self.roam_to.is_none() {
            let holes: Vec<Vec3> = self
                .used
                .clone()
                .into_iter()
                .filter_map(|k| self.top_of(s, k))
                .collect();
            let clear = |to: Vec3| {
                let way = tangent(to - s.feet, s.up);
                let len = way.length().max(0.01);
                let dir = way / len;
                holes.iter().all(|h| {
                    let rel = tangent(*h - s.feet, s.up);
                    let along = rel.dot(dir).clamp(0.0, len);
                    (rel - dir * along).length() > 2.0
                })
            };
            let home = self
                .stations(s, Material::Workbench)
                .map(|(_, _, at)| at)
                .or(self.home);
            let pick = self
                // After bait, along the coast: earth by the water may be a
                // long way round a rocky shore.
                .fresh_cells(s, 5.0, if self.want_wet { 120.0 } else { 30.0 })
                .into_iter()
                .filter(|(_, top, _)| clear(*top))
                // Near home as well as near the feet, so the bot digs round
                // its workbench rather than wandering off across the map.
                .min_by(|a, b| {
                    let cost = |c: &(u32, Vec3, f32)| c.2 + home.map_or(0.0, |h| h.distance(c.1));
                    cost(a).total_cmp(&cost(b))
                })
                .map(|c| c.1);
            info!(
                "showcase: roaming to fresh ground ({})",
                if pick.is_some() {
                    "a clear cell"
                } else {
                    "anywhere"
                }
            );
            self.roam_to = Some(pick.unwrap_or_else(|| dry_ground(s)));
        }
        let to = self.roam_to.expect("set above");
        self.roam_s += s.dt;
        // Somewhere it cannot get to in time: somewhere else.
        if self.walk_to(s, out, to, 1.2) != Walked::Going || self.roam_s > 12.0 {
            self.roam_to = None;
            self.roam_s = 0.0;
        }
    }

    fn next_phase(&mut self) {
        self.phase += 1;
        self.phase_s = 0.0;
    }

    fn until_met(&self, s: &Sight, until: &Until) -> bool {
        match until {
            Until::Have(name, n) => carried(s.slots, name) >= *n,
            Until::Mission(id) => mission_done(s, id),
            Until::Times(n) => self.count >= *n,
        }
    }
}

#[derive(PartialEq, Eq)]
enum Walked {
    There,
    Going,
    Stuck,
}

/// Count this frame's deeds from the game's own messages.
#[allow(clippy::too_many_arguments)]
pub fn tally(
    mut tally: ResMut<Tally>,
    mut did: MessageReader<pbd_app::missions::Did>,
    mut gained: MessageReader<pbd_app::hotbar::Gained>,
    mut planted: MessageReader<pbd_app::hotbar::Planted>,
    mut deeds: MessageReader<pbd_app::husbandry::Deed>,
    mut cooked: MessageReader<pbd_app::kitchen::Cooked>,
    mut ate: MessageReader<pbd_app::kitchen::Ate>,
) {
    use pbd_core::missions::Kind;
    for d in did.read() {
        match d.0.kind {
            Kind::Gather => tally.dug += 1,
            Kind::Place => tally.placed += 1,
            Kind::Cast => tally.cast += 1,
            Kind::Catch => tally.caught += 1,
            Kind::Till => tally.tilled += 1,
            _ => {}
        }
    }
    for g in gained.read() {
        match g.how {
            pbd_app::hotbar::How::Picked => tally.picked += 1,
            pbd_app::hotbar::How::Harvested => tally.harvested += 1,
            pbd_app::hotbar::How::Collected => tally.collected += 1,
            pbd_app::hotbar::How::Gathered => tally.gathered += 1,
            _ => {}
        }
    }
    tally.planted += planted.read().count() as u32;
    for deed in deeds.read() {
        match deed {
            pbd_app::husbandry::Deed::Tamed { .. } => tally.tamed += 1,
            pbd_app::husbandry::Deed::Penned { .. } => tally.penned += 1,
            pbd_app::husbandry::Deed::PenBuilt { .. } => {}
        }
    }
    tally.cooked += cooked.read().map(|c| u32::from(c.count)).sum::<u32>();
    tally.ate += ate.read().count() as u32;
}

/// The input side of the bot's frame.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Hands<'w, 's> {
    keys: ResMut<'w, ButtonInput<KeyCode>>,
    /// The keyboard's own events, which the bot never writes.
    real: MessageReader<'w, 's, bevy::input::keyboard::KeyboardInput>,
    mouse: ResMut<'w, ButtonInput<MouseButton>>,
    motion: ResMut<'w, AccumulatedMouseMotion>,
    wheel: MessageWriter<'w, MouseWheel>,
    /// The window, for the pointer's place over an open screen.
    pointer: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
}

/// The world side of the bot's frame.
#[derive(bevy::ecs::system::SystemParam)]
pub struct World<'w, 's> {
    time: Res<'w, Time>,
    /// The walker's own world, for the route model (bot-pathfinding 9.8).
    walk: pbd_app::walking::WalkWorld<'w>,
    /// Absent in a test's app, which has a camera and no walker plugin.
    state: Option<ResMut<'w, pbd_app::walking::WalkingState>>,
    walkers: Query<'w, 's, &'static Position, With<pbd_app::walking::Walker>>,
    /// The walker's `Position` is local; the bot steers by planet points.
    space: pbd_app::SimSpace<'w>,
    cameras: Query<'w, 's, &'static GlobalTransform, With<pbd_app::walking::WalkingCamera>>,
    /// Render space to planet-local (`movement-smoothness` design 6.1).
    frame: Option<Res<'w, pbd_app::planet::PlanetRenderFrame>>,
    windows: Query<'w, 's, Entity, With<PrimaryWindow>>,
    /// The town tree's record (a shot's `until` may name its missions).
    town_missions: Option<Res<'w, pbd_app::town_missions::TownMissions>>,
    /// The talk panel's buttons (`Trade`).
    talk_buttons: Query<'w, 's, &'static super::talk::TalkAction>,
    /// The pieces in reach, the seat taken and the container open
    /// (`Furniture`).
    pieces: Res<'w, super::furniture::Pieces>,
    sitting: Res<'w, super::furniture::Sitting>,
    store_view: Res<'w, super::furniture::StoreView>,
    /// The town jobs taken (`Job`).
    economy: Option<Res<'w, pbd_app::economy::Economy>>,
    /// The townsfolk one can talk to (`Talk`).
    talkers: Query<
        'w,
        's,
        (
            &'static pbd_app::economy::Talker,
            &'static GlobalTransform,
            Option<&'static Visibility>,
        ),
    >,
    fine: Option<Res<'w, PlanetFine>>,
    contact: Option<Res<'w, PlanetContact>>,
    save: Res<'w, WorldSave>,
    hotbar: Res<'w, super::slots::Hotbar>,
    tools: Res<'w, pbd_app::fish::ToolSlot>,
    aim: Res<'w, Aim>,
    screen: Res<'w, Screen>,
    fishery: Option<Res<'w, pbd_app::fish::Fishery>>,
    yard: Option<Res<'w, pbd_app::husbandry::Farmyard>>,
    missions: Res<'w, pbd_app::missions::Missions>,
    chain: Option<Res<'w, pbd_app::missions::MissionChain>>,
    recipes: Res<'w, pbd_app::config::Recipes>,
    land: Res<'w, pbd_app::config::HusbandryConfig>,
    farm: Res<'w, pbd_app::config::FarmConfig>,
    gather: Res<'w, pbd_app::config::GatherConfig>,
    picker: Res<'w, super::equipment::Picker>,
    key: Option<Res<'w, pbd_app::controls::PickerKey>>,
    tally: Res<'w, Tally>,
    sun: Res<'w, pbd_app::sky::Sun>,
    map_view: Option<Res<'w, super::map_screen::MapView>>,
    scatter: Option<Res<'w, pbd_app::config::ScatterSettings>>,
    /// What F does now, for the status line (a stall reads off it).
    interact: Option<Res<'w, pbd_app::interact::Interact>>,
    /// The compass's tick on a site's next piece (the Site act).
    site_tick: Option<Res<'w, super::construction::SiteTick>>,
    /// The cast's speeds and charge, to see where a float would land.
    fauna: Res<'w, pbd_app::config::FaunaConfig>,
    /// The world's towns (the `Seek("town")` act walks to the nearest).
    towns: Option<Res<'w, pbd_app::towns::Towns>>,
    /// The craft the player is aboard, if any.
    aboard: Option<Res<'w, pbd_app::vehicles::Aboard>>,
    /// The map: its base's texels, its layers, what the legend chose and
    /// where the legend's rows are (the `MapGoal` act).
    map_raster: Option<Res<'w, super::map_screen::MapRaster>>,
    map_layers: Option<Res<'w, pbd_app::world_map::MapLayers>>,
    map_choice: Option<Res<'w, super::map_screen::MapChoice>>,
    legend: Query<
        'w,
        's,
        (
            &'static super::map_screen::MapButton,
            &'static bevy::ui::UiGlobalTransform,
        ),
    >,
    /// The path picker (the `Path` act).
    path_picker: Option<Res<'w, super::path_picker::Picker>>,
    /// The mission tree's cards, where they are drawn (the `Focus` act
    /// clicks one).
    cards: Query<
        'w,
        's,
        (
            &'static super::mission_tree::Card,
            &'static bevy::ui::UiGlobalTransform,
        ),
    >,
}

/// The bot's frame: look, decide, press.
#[allow(clippy::too_many_arguments)]
/// The bot's time this frame, ms, as f64 bits: read by the frame log.
pub static BOT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct BotTimer(std::time::Instant);
impl Drop for BotTimer {
    fn drop(&mut self) {
        BOT_MS.store(
            (self.0.elapsed().as_secs_f64() * 1e3).to_bits(),
            std::sync::atomic::Ordering::Relaxed,
        );
    }
}

/// The bot's frame: look, decide, press.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    mut commands: Commands,
    mut player: ResMut<Player>,
    mut pending: ResMut<PendingClick>,
    mut hands: Hands,
    mut w: World,
    mut captions: Query<&mut pbd_app::ui_kit::KitText, With<CaptionText>>,
    mut exit: MessageWriter<AppExit>,
    control: Option<Res<control::Control>>,
) {
    // MEASUREMENT (`memory-leak`): the bot's own time on the main thread,
    // into the frame log's `bot_ms`, so a run's frames can be read with the
    // measuring instrument's cost taken out.
    let _bot_timer = BotTimer(std::time::Instant::now());
    let live = control.is_some();
    let player = &mut *player;
    let bot = &mut player.bot;
    // Last frame's taps come up.
    for key in std::mem::take(&mut bot.released) {
        hands.keys.release(key);
    }
    if bot.tap_lmb_down {
        hands.mouse.release(MouseButton::Left);
        bot.tap_lmb_down = false;
    }
    if bot.rmb_down {
        hands.mouse.release(MouseButton::Right);
        bot.rmb_down = false;
    }
    if bot.failed {
        // A few frames for the stall's still, then out with an error.
        bot.fail_frames += 1;
        if bot.fail_frames == 20 {
            exit.write(AppExit::error());
        }
        return;
    }
    if w.state.as_ref().is_some_and(|s| !s.active) {
        return;
    }
    let now = w.time.elapsed_secs();
    let dt = w.time.delta_secs().min(0.1);
    if let Some(ended) = bot.ended {
        if now - ended > 3.0 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let (Some(fine), Some(contact), Some(chain)) =
        (w.fine.as_deref(), w.contact.as_deref(), w.chain.as_deref())
    else {
        return;
    };
    let (Ok(position), Ok(camera)) = (w.walkers.single(), w.cameras.single()) else {
        return;
    };
    // The walker reads the bot's keys with the pointer captured; while a
    // panel is open it lets go, as it does for a player.
    if let Some(state) = w.state.as_mut() {
        state.scripted = *w.screen == Screen::Playing;
    }
    if bot.home.is_none()
        && let Ok(p) = w.walkers.single()
    {
        bot.home = Some(w.space.origin().query_point(p.0));
    }
    let started = *bot.started.get_or_insert_with(|| {
        info!("SHOWCASE_START {}", player.name);
        info!("SHOWCASE_GOAL {}", player.file.goal);
        now
    });
    let set_caption = |captions: &mut Query<&mut pbd_app::ui_kit::KitText, With<CaptionText>>,
                       text: &str| {
        for mut t in captions.iter_mut() {
            if t.text != text {
                t.text = Localized::verbatim(text.to_string());
            }
        }
    };
    // The goal, said first, for a few seconds.
    if now - started < 4.0 {
        set_caption(&mut captions, &player.file.goal);
        return;
    }
    // Where the player looks, off the camera the walker's mouse-look turns.
    let feet = w.space.origin().query_point(position.0);
    let up = feet.normalize_or(Vec3::Y);
    let look = camera.forward().as_vec3();
    let heading = tangent(look, up).normalize_or(up.any_orthonormal_vector());
    let pitch = look.dot(up).clamp(-1.0, 1.0).asin();
    let sight = Sight {
        now,
        dt,
        feet,
        up: feet.normalize_or(Vec3::Y),
        eye: pbd_app::render_origin::local_of(w.frame.as_deref(), camera.translation()),
        look: camera.forward().as_vec3(),
        heading,
        pitch,
        fine,
        contact,
        save: &w.save,
        slots: &w.hotbar.0,
        tools: &w.tools.0,
        aim: w.aim.target,
        walk: w.walk.query(),
        screen: *w.screen,
        fishery: w.fishery.as_deref(),
        yard: w.yard.as_deref(),
        origin: w.space.origin(),
        missions: &w.missions,
        chain: &chain.0,
        recipes: &w.recipes,
        land: w.land.0.roster(pbd_core::fauna::HOME_BODY),
        herds: &w.land.0.herds,
        farm: &w.farm,
        gather: &w.gather,
        picker: w.picker.highlight,
        picking: w.key.as_deref().is_some_and(|k| k.holding),
        tally: *w.tally,
        hour: w.sun.clock.hour(),
        map_view: w.map_view.as_deref().copied(),
        window: hands
            .pointer
            .single()
            .ok()
            .map(|w| Vec2::new(w.width(), w.height())),
        odds: w.scatter.as_deref().map(pbd_app::clutter::odds),
        day: pbd_app::clutter::day_of(w.sun.clock.seconds),
        fishing: &w.fauna.0.fishing,
        map_texels: w.map_raster.as_deref().and_then(|r| r.base_texels()),
        map_layers: w
            .map_layers
            .as_deref()
            .map_or_else(Vec::new, |l| l.rasters.clone()),
        map_overlay: w.map_choice.as_deref().map(|c| c.overlay),
        legend: {
            let scale = hands.pointer.single().map_or(1.0, |w| w.scale_factor());
            w.legend
                .iter()
                .filter_map(|(button, t)| match button {
                    super::map_screen::MapButton::Overlay(
                        super::map_screen::MapOverlay::Layer(k),
                    ) => Some((*k, t.translation / scale)),
                    _ => None,
                })
                .collect()
        },
        towns: w.towns.as_deref().map_or_else(Vec::new, |t| {
            t.held
                .iter()
                .map(|h| h.point(planet_radius()).normalize_or(Vec3::Y))
                .collect()
        }),
        talkers: w
            .talkers
            .iter()
            .filter(|(_, _, v)| v.is_none_or(|v| *v != Visibility::Hidden))
            .map(|(t, g, _)| {
                (
                    t.site,
                    t.index,
                    pbd_app::render_origin::local_of(w.frame.as_deref(), g.translation()),
                )
            })
            .collect(),
        town: w.town_missions.as_deref().and_then(|t| t.progress()),
        talk_buttons: w.talk_buttons.iter().cloned().collect(),
        pieces: w
            .pieces
            .all
            .iter()
            .map(|p| {
                let site = match &p.owner {
                    super::furniture::Owner::Town { site, .. } => Some(*site),
                    super::furniture::Owner::Player => None,
                };
                let aim = p.point(Vec3::new(0.0, p.kind.height_m().min(1.0) * 0.6, 0.0));
                (p.id, p.kind, aim, site)
            })
            .collect(),
        sitting: w.sitting.0.is_some(),
        store_open: w.store_view.open.as_ref().map(|o| {
            let first = o.store.slots.iter().position(|s| s.is_some());
            (o.id, o.store.coins, first)
        }),
        jobs: w.economy.as_deref().map_or_else(Vec::new, |e| {
            e.jobs
                .taken
                .iter()
                .map(|j| {
                    let count = j.objectives.first().map_or(1, |o| o.count);
                    (j.id, j.kind, count, e.jobs.is_done(j.id))
                })
                .collect()
        }),
        aboard: w.aboard.as_deref().is_some_and(|a| a.0.is_some()),
        path_picker: w.path_picker.as_deref().is_some_and(|p| p.shown),
        site_tick: w.site_tick.as_deref().and_then(|t| t.1),
        f_offer: w.interact.as_deref().is_some_and(|i| i.now.is_some()),
        can_drink: w
            .interact
            .as_deref()
            .and_then(|i| i.now.as_ref())
            .is_some_and(|o| o.act == pbd_app::interact::Act::Drink),
        cards: {
            let scale = hands.pointer.single().map_or(1.0, |w| w.scale_factor());
            w.cards
                .iter()
                .map(|(card, t)| (card.0, t.translation / scale))
                .collect()
        },
    };
    // Hot reload (`bot-control`): the shot file edited while the run plays
    // is read again once a second; the current shot starts over on the new
    // acts, the bot keeping its memory. A file that does not parse is
    // logged and the old one kept.
    if live && now - bot.file_checked > 1.0 {
        bot.file_checked = now;
        let path = file::dir().join(format!("{}.ron", player.name));
        let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if bot.file_seen.is_none() {
            bot.file_seen = changed;
        } else if changed.is_some() && changed != bot.file_seen {
            bot.file_seen = changed;
            match file::load(&player.name) {
                Ok(file) => {
                    info!(
                        "BOT_CONTROL hot reload: {} shots; shot {} starts over",
                        file.shots.len(),
                        bot.shot + 1
                    );
                    player.file = file;
                    bot.act = 0;
                    bot.injected.clear();
                    bot.paused = false;
                    bot.reset_act(&sight);
                }
                Err(error) => warn!("BOT_CONTROL hot reload refused: {error}"),
            }
        }
    }
    // Live control (`bot-control`): this frame's commands, answered now.
    if let Some(control) = control.as_deref() {
        for command in control.drain() {
            let cmd = command.body["cmd"].as_str().unwrap_or("").to_string();
            let answer = match cmd.as_str() {
                "status" => {
                    let shot = player.file.shots.get(bot.shot);
                    let pbd_app::place::Place { lat, lon, .. } =
                        pbd_app::place::Place::of(sight.up);
                    let mission = sight.missions.progress.focused(sight.chain).map(|m| {
                        serde_json::json!({
                            "id": m.id,
                            "title": m.title,
                            "counts": sight.missions.progress.counts(m),
                            "of": m.objectives.iter().map(|o| o.count).collect::<Vec<_>>(),
                        })
                    });
                    serde_json::json!({
                        "ok": true,
                        "shot": bot.shot + 1,
                        "shots": player.file.shots.len(),
                        "caption": shot.map(|s| s.caption.clone()),
                        "act": bot.act + 1,
                        "acts": shot.map(|s| s.acts.iter().map(|a| format!("{a:?}")).collect::<Vec<_>>()),
                        "injected": bot.injected.iter().map(|a| format!("{a:?}")).collect::<Vec<_>>(),
                        "phase": bot.phase,
                        "phase_s": bot.phase_s,
                        "act_s": bot.act_s,
                        "shot_s": bot.shot_s,
                        "paused": bot.paused,
                        "lat": lat,
                        "lon": lon,
                        "height_m": sight.feet.length() - planet_radius(),
                        "aim": sight.aim.map(|t| (t.dig.cell, t.dig.layer)),
                        "aim_material": sight.aim
                            .and_then(|t| digging::material_of(sight.fine, sight.save, (t.dig.cell, t.dig.layer)))
                            .map(|m| format!("{m:?}")),
                        "f": w.interact.as_deref().and_then(|i| i.now.as_ref()).map(|o| String::from(o.words())),
                        "in_hand": format!("{:?}", sight.tools.held()),
                        "aboard": sight.aboard,
                        "selected": sight.slots.held().map(|st| format!("{:?} x{}", st.item, st.count)),
                        "screen": format!("{:?}", sight.screen),
                        "mission": mission,
                        "hour": sight.hour,
                    })
                }
                "do" => match command.body["act"].as_str().map(ron::from_str::<file::Act>) {
                    Some(Ok(act)) => {
                        info!("BOT_CONTROL do {act:?}");
                        think::note(format!("was asked to start {}", think::plain(&act)));
                        bot.injected.push_back(act);
                        bot.reset_act(&sight);
                        serde_json::json!({"ok": true, "queued": bot.injected.len()})
                    }
                    Some(Err(error)) => {
                        serde_json::json!({"ok": false, "error": error.to_string()})
                    }
                    None => serde_json::json!({"ok": false, "error": "do takes \"act\""}),
                },
                "skip" => {
                    bot.injected_started = false;
                    if bot.injected.pop_front().is_none() {
                        bot.act += 1;
                    }
                    bot.reset_act(&sight);
                    info!("BOT_CONTROL skip");
                    serde_json::json!({"ok": true, "act": bot.act + 1})
                }
                "skip_shot" => {
                    bot.injected.clear();
                    bot.shot += 1;
                    bot.act = 0;
                    bot.shot_s = 0.0;
                    bot.reset_act(&sight);
                    info!("BOT_CONTROL skip_shot");
                    serde_json::json!({"ok": true, "shot": bot.shot + 1})
                }
                "pause" => {
                    bot.paused = true;
                    serde_json::json!({"ok": true})
                }
                "resume" => {
                    bot.paused = false;
                    bot.reset_act(&sight);
                    serde_json::json!({"ok": true})
                }
                "still" => {
                    let path = command.body["path"]
                        .as_str()
                        .map(PathBuf::from)
                        .unwrap_or_else(|| {
                            std::env::temp_dir()
                                .join(format!("pbd-bot-still-{}.png", (now * 1000.0) as u64))
                        });
                    commands
                        .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
                        .observe(bevy::render::view::screenshot::save_to_disk(path.clone()));
                    serde_json::json!({"ok": true, "path": path.display().to_string(), "note": "written next frame"})
                }
                "reload" => match file::load(&player.name) {
                    Ok(file) => {
                        player.file = file;
                        info!("BOT_CONTROL reload: {} shots", player.file.shots.len());
                        serde_json::json!({"ok": true, "shots": player.file.shots.len()})
                    }
                    Err(error) => serde_json::json!({"ok": false, "error": error}),
                },
                other => serde_json::json!({"ok": false, "error": format!("no command {other:?}")}),
            };
            let _ = command.reply.send(answer.to_string());
        }
    }
    let bot = &mut player.bot;
    // Ctrl+Shift+F: the player takes the controls, or gives them back.
    let mut toggle = false;
    for event in hands.real.read() {
        let down = event.state == bevy::input::ButtonState::Pressed;
        match event.key_code {
            KeyCode::ControlLeft | KeyCode::ControlRight => bot.real_ctrl = down,
            KeyCode::ShiftLeft | KeyCode::ShiftRight => bot.real_shift = down,
            KeyCode::KeyF if down && !event.repeat && bot.real_ctrl && bot.real_shift => {
                toggle = true;
            }
            _ => {}
        }
    }
    if toggle {
        hands.keys.clear_just_pressed(KeyCode::KeyF);
        bot.taken = !bot.taken;
        if bot.taken {
            info!("BOT_CONTROL taken by the player");
            apply(bot, &mut hands, &w, &mut pending, Intent::default());
        } else {
            info!("BOT_CONTROL given back to the bot");
            bot.reset_act(&sight);
        }
    }
    if bot.taken {
        return;
    }
    // Paused: nothing pressed, every held key up, the clocks stopped.
    if bot.paused {
        apply(bot, &mut hands, &w, &mut pending, Intent::default());
        return;
    }
    let Some(shot) = player.file.shots.get(bot.shot).cloned() else {
        bot.ended = Some(now);
        let done: Vec<&String> = sight.missions.progress.done.iter().collect();
        info!("SHOWCASE_DONE missions in the save: {done:?}");
        info!("SHOWCASE_END {}", player.name);
        return;
    };
    if bot.shot_s == 0.0 && bot.act == 0 && bot.act_s == 0.0 {
        info!("SHOT {} {}", bot.shot + 1, shot.caption);
        // One goal on screen at a time: the game's own mission tracker says
        // what is being done; a caption only says when time is sped up
        // (`mission-playthrough` 3.5).
        let caption = if shot.rate.is_some_and(|r| r > 1.0) {
            shot.caption.as_str()
        } else {
            ""
        };
        set_caption(&mut captions, caption);
        match shot.rate {
            Some(rate) => commands.insert_resource(pbd_app::sky::ClockRate(rate)),
            None => commands.remove_resource::<pbd_app::sky::ClockRate>(),
        }
        bot.mark = sight.tally;
    }
    // A shown caption carries the world clock, so a sleep's start and wake
    // hours can be read off the video (the bedroll playtest).
    if shot.rate.is_some_and(|r| r > 1.0) {
        let h = w.sun.clock.hour().rem_euclid(24.0);
        let caption = format!(
            "{}  [{:02}:{:02}]",
            shot.caption,
            h as u32,
            (h.fract() * 60.0) as u32
        );
        set_caption(&mut captions, &caption);
    }
    // The bot's thinking in the run's console, three times a second.
    if (bot.shot_s / 0.33).floor() != ((bot.shot_s + dt) / 0.33).floor() {
        let act_now = bot
            .injected
            .front()
            .map(think::plain)
            .or_else(|| shot.acts.get(bot.act).map(think::plain))
            .unwrap_or_default();
        let queue: Vec<String> = bot
            .injected
            .iter()
            .skip(1)
            .map(|a| format!("{a:?}"))
            .collect();
        let moved = bot
            .think_anchor
            .map_or(0.0, |(at, _)| tangent(sight.feet - at, sight.up).length());
        if bot.think_anchor.is_none_or(|(_, t)| sight.now - t > 5.0) {
            bot.think_anchor = Some((sight.feet, sight.now));
        }
        let doing = match (bot.goal, bot.phase) {
            (Some(Goal::Point(..)), 0) => {
                format!("walking to it, {:.0} m away", bot.goal_distance(&sight))
            }
            (_, 0) => "getting ready".to_string(),
            _ => "working on it".to_string(),
        };
        let f_words = w
            .interact
            .as_deref()
            .and_then(|i| i.now.as_ref())
            .map(|o| o.words().into_string());
        let tool = match sight.tools.held() {
            Some(t) => format!("{t:?}").to_lowercase(),
            None => "nothing (bare hands or a block)".to_string(),
        };
        let stuck = match bot.unstick.map(|u| u.by) {
            Some(by) => format!("yes, trying to get out ({})", think::plain(&by)),
            None if moved < 0.3 && bot.phase == 0 && bot.goal.is_some() => {
                format!(
                    "maybe: not moved in 5 s ({:.0} s on this step)",
                    bot.phase_s
                )
            }
            None => format!("no (moved {moved:.1} m in the last 5 s)"),
        };
        think::draw(&[
            format!("Goal:     {}", shot.caption),
            format!("Doing:    {act_now}"),
            format!("          {doing}; {:.0} s on this step", bot.phase_s),
            format!(
                "Next:     {}",
                if queue.is_empty() {
                    "nothing queued".to_string()
                } else {
                    queue.join(", ")
                }
            ),
            format!(
                "F offers: {}",
                f_words.unwrap_or_else(|| "nothing".to_string())
            ),
            format!("Holding:  {tool}"),
            format!("Stuck?    {stuck}"),
        ]);
    }
    // Where the bot is in its acts, every ten seconds, so a stall can be
    // read off the log.
    if (bot.shot_s / 10.0).floor() != ((bot.shot_s + dt) / 10.0).floor() {
        info!(
            "SHOWCASE_STATUS shot {} act {} phase {} ({:.1} s) goal {:?} screen {:?} aim {:?} in hand {:?} F {:?}",
            bot.shot + 1,
            bot.act + 1,
            bot.phase,
            bot.phase_s,
            bot.goal,
            sight.screen,
            sight.aim.map(|t| (t.dig.cell, t.dig.layer)),
            sight.tools.held(),
            w.interact
                .as_deref()
                .and_then(|i| i.now.as_ref())
                .map(|o| o.words()),
        );
    }
    // A still a few seconds into the first shot played, so a run's setup
    // (where it stands, what is on screen) is checked before it plays on.
    if bot.still == 0 && bot.shot_s < 3.0 && bot.shot_s + dt >= 3.0 {
        bot.want_still = true;
    }
    bot.shot_s += dt;
    bot.act_s += dt;
    bot.phase_s += dt;
    // The shot's missions done: the shot is over, whatever acts are left
    // (a world resumed part way through a mission, or a mission met sooner
    // than its acts expected). Not with a panel open: it is shut first.
    // Nor in the middle of a station's job: what was ordered is waited for
    // and taken out first (2026-11-21: the iron pickaxe counted when queued,
    // the shot ended, and the bot walked off without it or its old one).
    let at_station = bot.injected.is_empty()
        && matches!(
            shot.acts.get(bot.act),
            Some(file::Act::Bench(..) | file::Act::Smelt(..) | file::Act::Cook(..))
        )
        && bot.phase > 0;
    if !shot.until.is_empty()
        && *w.screen == Screen::Playing
        && !at_station
        && bot.act < shot.acts.len()
        && shot.until.iter().all(|id| mission_done(&sight, id))
    {
        bot.act = shot.acts.len();
    }
    // Dead in a Survival world: wake up and fetch the bag first, then on
    // with what was being done.
    if sight.screen == Screen::Dead && bot.injected.front() != Some(&file::Act::Revive) {
        info!("showcase: died; waking up to fetch the bag");
        bot.deaths += 1;
        bot.injected.push_front(file::Act::Revive);
        bot.reset_act(&sight);
    }
    let mut out = Intent::default();
    if let Some(act) = bot.injected.front().cloned() {
        // A queued act starts with its own clock (it inherited the shot's,
        // and a Fell queued 193 s into a Wait failed its 180 s limit at once).
        if !bot.injected_started {
            bot.reset_act(&sight);
            bot.injected_started = true;
        }
        let status = run(
            bot,
            &act,
            &sight,
            &mut out,
            &mut commands,
            player.stills.as_ref(),
        );
        match status {
            Status::Running => {}
            Status::Done => {
                info!("BOT_CONTROL done {act:?}");
                think::note(format!("finished {}", think::plain(&act)));
                bot.injected.pop_front();
                bot.reset_act(&sight);
                bot.injected_started = false;
            }
            Status::Fail(why) => {
                warn!("BOT_CONTROL failed {act:?}: {why}");
                think::note(format!("gave up {}: {why}", think::plain(&act)));
                bot.injected.pop_front();
                bot.reset_act(&sight);
                bot.injected_started = false;
            }
        }
        bot.dig_act = matches!(
            act,
            file::Act::Dig(..)
                | file::Act::Mine(..)
                | file::Act::Site(_)
                | file::Act::Basin(_)
                | file::Act::Fell(_)
        );
        bot.spare_stations(&sight, &mut out);
        out.work_right = sight.screen == Screen::Playing && work_right(&sight, out.strike);
        bot.surface(&sight, Some(&act), &mut out);
        bot.unstick_watch(&sight, Some(&act), &mut out);
        // MEASUREMENT (run87: the Build act's route walk never moved the
        // bot): what the act's intent is after the watches.
        if (bot.act_s % 2.0) < sight.dt * 1.5 {
            info!(
                "BOT_INTENT held {:?} look {:?} taps {:?} screen {:?}",
                out.held, out.look, out.taps, sight.screen
            );
        }
        apply(bot, &mut hands, &w, &mut pending, out);
        return;
    }
    let status = match shot.acts.get(bot.act) {
        Some(act) => {
            let act = act.clone();
            run(
                bot,
                &act,
                &sight,
                &mut out,
                &mut commands,
                player.stills.as_ref(),
            )
        }
        None => {
            if shot.until.iter().all(|id| mission_done(&sight, id)) {
                Status::Done
            } else if shot.repeat {
                bot.act = 0;
                bot.reset_act(&sight);
                Status::Running
            } else if bot.act_s < ACTS_END_GRACE_S {
                // The mission's count lands a frame or two after the act
                // that earned it (overnight 7: the long swim's "done" one
                // frame after the shot failed on it).
                Status::Running
            } else {
                Status::Fail(format!(
                    "its acts ended with {:?} not done",
                    shot.until
                        .iter()
                        .filter(|id| !mission_done(&sight, id))
                        .collect::<Vec<_>>()
                ))
            }
        }
    };
    // A still an act asked for in the middle of its work (a panel in
    // use, a fish on the line).
    if bot.want_still {
        still(bot, &mut commands, player.stills.as_ref());
    }
    let status = if bot.shot_s > shot.max_s && !live {
        Status::Fail(format!("over its {} s", shot.max_s))
    } else if let Some(why) = bot.progress_watch(&sight)
        && !live
    {
        Status::Fail(why)
    } else {
        status
    };
    match status {
        Status::Running => {}
        Status::Done if bot.act >= shot.acts.len() => {
            info!(
                "SHOT_DONE {} in {:.1} s{}",
                bot.shot + 1,
                bot.shot_s,
                if shot.until.is_empty() {
                    String::new()
                } else {
                    format!(", missions {:?} done", shot.until)
                }
            );
            bot.shot += 1;
            bot.act = 0;
            bot.shot_s = 0.0;
            bot.reset_act(&sight);
            checkpoint(sight.save, bot.shot + 1);
        }
        Status::Done => {
            bot.act += 1;
            bot.reset_act(&sight);
        }
        Status::Fail(why) => {
            let current = sight
                .missions
                .progress
                .current(sight.chain)
                .map(|m| {
                    format!(
                        "{} at {:?} of {:?}",
                        m.id,
                        sight.missions.progress.counts(m),
                        m.objectives.iter().map(|o| o.count).collect::<Vec<_>>()
                    )
                })
                .unwrap_or_default();
            error!(
                "SHOWCASE_STALL shot {} ({}) act {} {:?}: {why}; mission {current}",
                bot.shot + 1,
                shot.caption,
                bot.act + 1,
                shot.acts.get(bot.act)
            );
            if live {
                // Driven live: hold here, keys up, for a look and a nudge.
                bot.paused = true;
                bot.reset_act(&sight);
                apply(bot, &mut hands, &w, &mut pending, Intent::default());
                return;
            }
            bot.failed = true;
            // What it was looking at, for whoever reads the stall.
            if let Some(dir) = player.stills.as_ref() {
                commands
                    .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
                    .observe(bevy::render::view::screenshot::save_to_disk(
                        dir.join("stall.png"),
                    ));
            }
            return;
        }
    }
    bot.spare_stations(&sight, &mut out);
    out.work_right = sight.screen == Screen::Playing && work_right(&sight, out.strike);
    // The act running now: a queued one first (`bot_do`), else the shot's.
    let act = bot
        .injected
        .front()
        .cloned()
        .or_else(|| shot.acts.get(bot.act).cloned());
    bot.surface(&sight, act.as_ref(), &mut out);
    bot.unstick_watch(&sight, act.as_ref(), &mut out);
    bot.dig_act = matches!(
        act,
        Some(file::Act::Dig(..) | file::Act::Mine(..) | file::Act::Site(_))
    );
    apply(bot, &mut hands, &w, &mut pending, out);
}

impl Bot {
    /// The progress watchdog (owner, 2026-11-29: "the bot is STUCK"): no
    /// three metres walked, no mission count and nothing in the pack
    /// changed in `STALL_S`, and the act stalls out with that reason
    /// rather than loop on.
    fn progress_watch(&mut self, s: &Sight) -> Option<String> {
        let state = progress_state(s);
        match self.progress {
            Some((at, was, since))
                if was == state && tangent(s.feet - at, s.up).length() < 3.0 =>
            {
                stalled_for(s.now - since).then(|| {
                    format!(
                        "no progress in {STALL_S:.0} s (not three metres walked, no mission or pack change)"
                    )
                })
            }
            _ => {
                self.progress = Some((s.feet, state, s.now));
                None
            }
        }
    }

    fn reset_act(&mut self, s: &Sight) {
        self.progress = None;
        self.no_dig = false;
        self.hunt_skip.clear();
        self.hunt_best = None;
        self.hunt_climb_s = 0.0;
        self.hunt_climb_from = None;
        self.drink_retarget = false;
        self.drink_taps = 0;
        self.drink_tap_at = 0.0;
        self.fire_follow = None;
        self.act_s = 0.0;
        self.phase = 0;
        self.phase_s = 0.0;
        self.count = 0;
        self.tries = 0;
        self.station_misses = 0;
        self.goal = None;
        self.sel = (0, 0.0);
        self.mark = s.tally;
        self.walk_anchor = None;
        self.plan = None;
        self.look_goal = None;
        self.mine_dir = None;
        self.mine_from = None;
        self.mine_turns = 0;
        self.herd_goal = None;
        self.mine_walk_s = 0.0;
        self.away_from = None;
        self.bag_best = None;
        self.route = None;
        self.route_block.clear();
        self.want_wet = false;
        self.stuck_s = 0.0;
        self.through = None;
        self.ore_goal = None;
        self.map_zoom = (0.0, 0);
        self.swim = None;
    }
}

/// Whether a work stroke goes on the right button (`dual-wield` design 1,
/// owner 2026-11-29: "the buttons CHANGE ONLY WHEN DUAL WEILD ACTIVE").
/// The game's own rule answers: the button whose hand holds the thing in
/// use, a weapon's strike or the tool's stroke (`Hands::tool_for`).
fn work_right(s: &Sight, strike: bool) -> bool {
    let hands = pbd_core::inventory::Hands::of(s.tools, s.slots, pbd_app::held::left_handed);
    stroke_on_right(&hands, strike)
}

fn stroke_on_right(hands: &pbd_core::inventory::Hands, strike: bool) -> bool {
    use pbd_core::inventory::Hand;
    // A strike is the weapon's hand: the left button, dual or not.
    if strike {
        return false;
    }
    hands.tool_for(Hand::Left).is_none() && hands.tool_for(Hand::Right).is_some()
}

/// The feet this far under the generated ground is a hole.
const TRAPPED_BELOW_M: f32 = 0.8;

fn below_ground(ground: f32, feet: f32) -> bool {
    ground - feet > TRAPPED_BELOW_M
}

/// How long nothing may change before an act stalls out.
const STALL_S: f32 = 150.0;

fn stalled_for(secs: f32) -> bool {
    secs > STALL_S
}

/// A hash of what counts as getting somewhere: the missions' counts and
/// the pack's and hotbar's stacks.
fn progress_state(s: &Sight) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(m) = s.missions.progress.current(s.chain) {
        m.id.hash(&mut h);
        format!("{:?}", s.missions.progress.counts(m)).hash(&mut h);
    }
    format!("{:?}", s.slots).hash(&mut h);
    h.finish()
}

/// Whether a step `rise` metres up (ground ahead less the feet) is one a
/// jump clears: the walker's jump lifts it about a cell.
fn jump_clears(rise: f32) -> bool {
    rise < JUMP_CLEARS_M
}

/// The highest rise a jump takes: one cell and a little.
const JUMP_CLEARS_M: f32 = 1.3;

/// Press what the frame asks for.
/// Past this many seconds with the eye under water and no dive asked for,
/// the bot holds the jump key to come up for air (the breath lasts about a
/// minute).
const SURFACE_AFTER_S: f32 = 20.0;

/// Seconds the jump key stays held once the eye is out of the water, for
/// the breath to come back (it refills in a few seconds).
const SURFACE_HOLD_S: f32 = 8.0;

impl Bot {
    /// Up for air when the eye has been under water too long and the act is
    /// not one that stays under on purpose (a dive, or sinking to a bag).
    fn surface(&mut self, s: &Sight, act: Option<&file::Act>, out: &mut Intent) {
        let stays_under = matches!(act, Some(file::Act::Dive(_) | file::Act::Revive));
        if s.screen == Screen::Playing && eye_wet(s) {
            self.under_s += s.dt;
        } else {
            self.under_s = 0.0;
        }
        // A planned build plans its breaths (bot-pathfinding 9.7): the
        // reactive surfacing never fires inside one, and doing so anyway is
        // a stall, said with its cause; the body still comes up for air.
        let planned = matches!(act, Some(file::Act::Build(_)));
        let after = if planned {
            pbd_app::survival::rules().breath.under_s - 3.0
        } else {
            SURFACE_AFTER_S
        };
        if planned && self.under_s > after && self.surfacing_s <= 0.0 {
            super::bot_build::fail(
                pbd_core::bot_plan::stuck::Detector::NoProgress,
                "the plan's own breaths keep the bot in air".into(),
                format!("under water {:.0} s with no planned breath", self.under_s),
                "the dry run's breath sums missed this stretch under water".into(),
            );
        }
        if self.under_s > after && !stays_under {
            if self.surfacing_s <= 0.0 {
                info!("showcase: under water {SURFACE_AFTER_S:.0} s; up for air");
            }
            self.surfacing_s = SURFACE_HOLD_S;
        }
        if self.surfacing_s > 0.0 && !stays_under {
            // Held while the eye is wet, then on for the hold's seconds.
            if !eye_wet(s) {
                self.surfacing_s -= s.dt;
            }
            out.held.insert(KeyCode::Space);
            out.held.remove(&KeyCode::KeyW);
        } else {
            self.surfacing_s = 0.0;
        }
    }
}

/// How far the feet are down a pit, for the ground watch: none when down
/// on purpose or in water, two cells in a pit, else under the surface.
fn pit_below(down_on_purpose_or_wet: bool, in_pit: bool, under_surface: f32) -> f32 {
    if down_on_purpose_or_wet {
        0.0
    } else if in_pit {
        2.0
    } else {
        under_surface
    }
}

/// Whether a dig at `layer` is into a bed under water below the feet
/// (`feet` the feet's layer, `water_over` the layer over it holds water).
fn under_water_bed(layer: usize, feet: usize, water_over: bool) -> bool {
    water_over && layer < feet
}

/// What holds the bot, for the unstick routine (owner, 2026-12-01: "No
/// such thing as stuck in this game. Place down blocks to rescue self").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StuckBy {
    /// Under water, asking for air, and not rising: a ceiling over the head
    /// (the long swim held 36 m out under an overhang and drowned).
    Roof,
    /// Going for a place more than 5 m off and no three metres nearer: a
    /// pit, a ledge, a bank (the revive's walk that never reached its bag).
    Held,
}

/// An unstick under way: why, since when, and the altitude and feet then.
#[derive(Clone, Copy, Debug)]
struct Unstick {
    by: StuckBy,
    since: f32,
    alt: f32,
    feet: Vec3,
}

/// One move of the unstick, as a player gets out: dig the block over the
/// head, build a block under the feet, or cut a step ahead and walk up it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnstickMove {
    DigUp,
    Build,
    CutStep,
}

/// Seconds asking for air without rising 0.3 m before the roof is dug.
/// Waiting is not stuck (validation pass 3, from Day pass 2: the night
/// waited by the fire in a hollow fired the get-out routine, which dug and
/// built about the camp): a `Wait` or an `Hour` stands still on purpose, so
/// the ground watch keeps out of it. Under water it still watches: a wait
/// with the eye under is a drowning, not a rest.
fn waiting_is_not_stuck(act: Option<&file::Act>, eye_under: bool) -> bool {
    !eye_under && matches!(act, Some(file::Act::Wait(_) | file::Act::Hour(_)))
}

/// A drink's next F is due: F would drink, sips are owed, and the last tap
/// is a gap ago (the first one gap into the phase).
fn drink_tap_due(can_drink: bool, taps: u32, owed: u32, since_last: f32, gap: f32) -> bool {
    can_drink && taps < owed && since_last >= gap
}

/// An `Hour` is reached at the hour, and an evening hour (18:00 on) also
/// any time later that night, to 05:00 (validation pass 3: a checkpoint
/// resumed at 21:00 waited 22 hours for 19:30).
fn hour_reached(target: f32, now: f32) -> bool {
    let behind = (target - now).rem_euclid(24.0);
    let at = !(0.5..=23.5).contains(&behind);
    let night = target >= 18.0 && (now >= target || now < 5.0);
    at || night
}

const UNSTICK_ROOF_S: f32 = 4.0;
/// Seconds the get-out routine digs up after a pillar is refused for want
/// of head room.
const ROOF_DIG_S: f32 = 4.0;
/// Seconds without three metres toward the place gone for before the bot
/// builds itself out.
const UNSTICK_HELD_S: f32 = 8.0;
/// One go of the unstick, seconds, before the act has the keys again.
const UNSTICK_MAX_S: f32 = 45.0;
/// Ground blocks the bot keeps in the pack for building itself out.
const UNSTICK_KEEP: u32 = 8;
/// Seconds a shot's acts may have ended before its missions must be done.
const ACTS_END_GRACE_S: f32 = 5.0;

/// Whether a swimmer asking for air this long and risen this much is under
/// a roof.
fn roof_held(asking_s: f32, risen: f32) -> bool {
    asking_s > UNSTICK_ROOF_S && risen < 0.3
}

/// Whether a walk to a place `off` metres away is held: under
/// `UNSTICK_GAIN_M` made (across or up) in `held_s` seconds.
fn ground_held(held_s: f32, moved: f32, off: f32) -> bool {
    off > 5.0 && moved < UNSTICK_GAIN_M && held_s > UNSTICK_HELD_S
}

/// Progress on a walk, m: the distance closed toward the place gone for
/// (`anchor_off` then, `off` now; nothing when not going anywhere) or the
/// height gained, whichever is more. Sliding along a bank closes nothing.
fn ground_gain(anchor_off: f32, off: f32, risen: f32) -> f32 {
    let closed = if anchor_off.is_finite() && off > 0.0 {
        anchor_off - off
    } else {
        0.0
    };
    closed.max(risen)
}

/// Metres across or up that count as getting somewhere.
const UNSTICK_GAIN_M: f32 = 1.5;

/// The stuck detector, pure (CLAUDE.md "A bot is never stuck"): asking for
/// air `asking_s` with `risen` m is a roof; the feet `below` m under the
/// ground around for `held_s` is a pit; a place `off` m away with `moved`
/// m made in `held_s` is a ledge, a bank or a hole.
fn detect_stuck(
    asking_s: f32,
    risen: f32,
    below: f32,
    held_s: f32,
    moved: f32,
    off: f32,
) -> Option<StuckBy> {
    if roof_held(asking_s, risen) {
        Some(StuckBy::Roof)
    } else if (below > 1.0 && held_s > 3.0 && moved < UNSTICK_GAIN_M)
        || ground_held(held_s, moved, off)
    {
        Some(StuckBy::Held)
    } else {
        None
    }
}

/// The move `t` seconds into an unstick: under a roof, dig up, then build
/// up on what was dug; held on the ground, build up, then cut a step, then
/// dig over the head. With no blocks, only the digging (which gives some).
fn unstick_move(by: StuckBy, t: f32, have_blocks: bool) -> UnstickMove {
    match by {
        StuckBy::Roof if t % 8.0 < 4.0 || !have_blocks => UnstickMove::DigUp,
        StuckBy::Roof => UnstickMove::Build,
        StuckBy::Held if have_blocks && t % 14.0 < 7.0 => UnstickMove::Build,
        StuckBy::Held if t % 14.0 < 10.5 => UnstickMove::CutStep,
        StuckBy::Held => UnstickMove::DigUp,
    }
}

/// Whether the unstick has freed the bot: out of the water two seconds or
/// up 1.5 m from under a roof; three metres on or two up from where it was
/// held.
///
/// `down` is how far the feet still are under the ground around: held, the
/// bot is freed only once that is a cell or less (day pass 2026-12-01: a
/// hole 5.4 m deep, "freed" 2.5 m up, the hunt walked back in, three
/// times).
fn unstick_freed(by: StuckBy, risen: f32, moved: f32, dry_s: f32, down: f32) -> bool {
    match by {
        StuckBy::Roof => dry_s > 2.0 || risen > 1.5,
        // Above a jump's top (about 1.3 m), so a jump is not a way out.
        StuckBy::Held => (moved >= 3.0 || risen >= 2.5) && down <= 1.0,
    }
}

/// Ground blocks to dig before an act that can strand the bot: a stack up
/// to twice the keep when under it, none otherwise.
fn blocks_to_gather(have: u32) -> u32 {
    if have < UNSTICK_KEEP {
        2 * UNSTICK_KEEP - have
    } else {
        0
    }
}

/// The ground's own blocks, which the bot builds with.
fn junk_block(item: Item) -> bool {
    matches!(
        item,
        Item::Block(
            Material::Dirt
                | Material::Grass
                | Material::Soil
                | Material::DryGrass
                | Material::Sand
                | Material::Stone
                | Material::Rock
        )
    )
}

/// Ground blocks carried.
fn blocks_carried(slots: &pbd_core::inventory::Slots) -> u32 {
    (0..CARRIED)
        .filter_map(|k| slots.get(k))
        .filter(|st| junk_block(st.item))
        .map(|st| u32::from(st.count))
        .sum()
}

/// Whether an act can strand the bot, so it keeps blocks for it.
fn strands(act: &file::Act) -> bool {
    matches!(
        act,
        file::Act::Swim(_)
            | file::Act::SwimOut(_)
            | file::Act::Dive(_)
            | file::Act::Hunt(..)
            | file::Act::Seek(_)
            | file::Act::ToMark
            | file::Act::Shore
            | file::Act::Fresh
    )
}

impl Bot {
    /// Where the bot is going, for the ground watch: the walk's point, the
    /// swim's place, or the newest dropped bag on a revive.
    fn going_to(&self, s: &Sight, act: Option<&file::Act>) -> Option<Vec3> {
        if let Some(Goal::Point(point, _)) = self.goal {
            return Some(point);
        }
        if let Some(run) = self.swim {
            return Some(run.target * (planet_radius() + surface_height(run.target)));
        }
        if matches!(act, Some(file::Act::Revive)) {
            return pbd_app::survival::bags(s.save)
                .into_iter()
                .max_by_key(|(id, _)| *id)
                .map(|(_, bag)| bag.at.pos.as_vec3());
        }
        None
    }

    /// The unstick routine, checked every frame outside every act so no
    /// loop inside one can hold the bot: under a roof in the water it digs
    /// up and builds up; held short of where it is going it builds a pillar
    /// under itself, cuts steps and digs over its head, with the blocks it
    /// keeps (and what it digs). Never a put-ashore: the player's own moves.
    fn unstick_watch(&mut self, s: &Sight, act: Option<&file::Act>, out: &mut Intent) {
        let on_purpose = matches!(
            act,
            Some(
                file::Act::Dive(_)
                    | file::Act::Pillar(_)
                    | file::Act::StepOff(_)
                    | file::Act::Leap(_)
                    | file::Act::Burst(_)
                    | file::Act::Hold(..)
                    // A site works its own pit: the basin is dug on purpose.
                    | file::Act::Site(_)
                    | file::Act::Build(_)
                    | file::Act::Basin(_)
            )
        ) || waiting_is_not_stuck(act, eye_wet(s));
        // A site's own standstill starts the routine; let it run to the end.
        let site_unstick =
            matches!(act, Some(file::Act::Site(_) | file::Act::Build(_))) && self.unstick.is_some();
        if s.screen != Screen::Playing || (on_purpose && !site_unstick) {
            self.unstick = None;
            self.surf_anchor = None;
            self.held_anchor = None;
            return;
        }
        let alt = s.feet.length() - planet_radius();
        if let Some(u) = self.unstick {
            let t = s.now - u.since;
            if eye_wet(s) {
                self.unstick_dry_s = 0.0;
            } else {
                self.unstick_dry_s += s.dt;
            }
            let moved = tangent(s.feet - u.feet, s.up).length();
            let risen = alt - u.alt;
            let down = pit_below(feet_wet(s), self.in_pit(s), surface_height(s.up) - alt);
            if unstick_freed(u.by, risen, moved, self.unstick_dry_s, down) || t > UNSTICK_MAX_S {
                info!(
                    "UNSTICK {} {:?} after {t:.0} s: {moved:.1} m on, {risen:.1} m up",
                    if t > UNSTICK_MAX_S {
                        "gave back"
                    } else {
                        "freed"
                    },
                    u.by
                );
                self.unstick = None;
                self.surf_anchor = None;
                self.held_anchor = None;
                self.climb_s = 0.0;
                self.plan = None;
                self.route = None;
                self.walk_anchor = None;
                self.stuck_s = 0.0;
                return;
            }
            *out = Intent::default();
            let blocks = blocks_carried(s.slots) > 0;
            // A pillar refused for want of head room is under a roof: dig up
            // through it for a while before building again (2026-12-03, the
            // shipyard playtest: "No room above" for 45 s under an overhang,
            // the routine given back three times without a metre gained).
            let refused = super::digging::NO_ROOM_ABOVE.load(std::sync::atomic::Ordering::Relaxed);
            if refused != self.roof_seen.0 {
                self.roof_seen = (refused, t + ROOF_DIG_S);
                info!("UNSTICK roof over the pillar: digging up");
            }
            let mv = if t < self.roof_seen.1 {
                UnstickMove::DigUp
            } else {
                unstick_move(u.by, t, blocks)
            };
            match mv {
                UnstickMove::DigUp => {
                    self.steer(s, out, s.heading, 1.45);
                    out.lmb = true;
                    if u.by == StuckBy::Roof {
                        out.held.insert(KeyCode::Space);
                    }
                }
                UnstickMove::Build => {
                    // The build half of the climb only.
                    if self.climb_s > 6.0 {
                        self.climb_s -= 6.0;
                    }
                    self.climb(s, out);
                }
                UnstickMove::CutStep => {
                    self.steer(s, out, s.heading, 0.25);
                    out.lmb = true;
                    out.held.insert(KeyCode::KeyW);
                    if (t % 1.0) < s.dt * 1.5 {
                        out.taps.push(KeyCode::Space);
                    }
                }
            }
            return;
        }
        // The water watch: asking for air (the jump held) with the eye under.
        let asking =
            eye_wet(s) && self.under_s > SURFACE_AFTER_S && out.held.contains(&KeyCode::Space);
        if asking {
            let (from, since) = *self.surf_anchor.get_or_insert((alt, s.now));
            if alt - from >= 0.3 {
                self.surf_anchor = Some((alt, s.now));
            } else if roof_held(s.now - since, alt - from) {
                warn!(
                    "UNSTICK roof: {:.0} s under, no rise in {:.0} s; digging up",
                    self.under_s,
                    s.now - since
                );
                self.start_unstick(StuckBy::Roof, s, alt);
                return;
            }
        } else {
            self.surf_anchor = None;
        }
        // The ground watch.
        let off = self
            .going_to(s, act)
            .map_or(0.0, |to| tangent(to - s.feet, s.up).length());
        // Down on purpose: a dig or a mine climbs out by its own steps.
        // In water on purpose (day pass 2026-12-01: a drink in a river's
        // gorge read as a pit and was built out of before its third sip):
        // water is no pit, a swimmer rises, and the roof watch has it.
        let digging = matches!(
            act,
            Some(
                file::Act::Dig(..)
                    | file::Act::Mine(..)
                    | file::Act::Drink(..)
                    | file::Act::Site(_)
                    | file::Act::Build(_)
                    | file::Act::Basin(_)
            )
        );
        let below = pit_below(
            digging || feet_wet(s),
            self.in_pit(s),
            surface_height(s.up) - alt,
        );
        if off <= 5.0 && below <= 1.0 {
            self.held_anchor = None;
            return;
        }
        let (anchor, since, anchor_off) = *self.held_anchor.get_or_insert((s.feet, s.now, off));
        // Progress is distance closed or height gained, never sliding along
        // a bank (validation pass 4: back and forth under a 2-block bank on
        // the walk to a far still reset the watch every few seconds).
        let moved = ground_gain(anchor_off, off, (s.feet - anchor).dot(s.up));
        if moved >= UNSTICK_GAIN_M {
            self.held_anchor = Some((s.feet, s.now, off));
        } else if detect_stuck(0.0, 1.0, below, s.now - since, moved, off) == Some(StuckBy::Held) {
            warn!(
                "UNSTICK held: {:.0} s without 3 m, {off:.0} m from where it goes; building out",
                s.now - since
            );
            self.start_unstick(StuckBy::Held, s, alt);
        }
    }

    /// How far the goal's point is from the feet (the readout).
    fn goal_distance(&self, s: &Sight) -> f32 {
        match self.goal {
            Some(Goal::Point(at, _)) => at.distance(s.feet),
            _ => 0.0,
        }
    }

    fn start_unstick(&mut self, by: StuckBy, s: &Sight, alt: f32) {
        think::note(format!("got stuck ({}), getting out", think::plain(&by)));
        self.unstick = Some(Unstick {
            by,
            since: s.now,
            alt,
            feet: s.feet,
        });
        self.unstick_dry_s = 0.0;
        self.climb_s = 0.0;
        self.roof_seen.1 = 0.0;
    }
}

fn apply(bot: &mut Bot, hands: &mut Hands, w: &World, pending: &mut PendingClick, mut out: Intent) {
    // Never the dig button on a field's tilled soil, whichever act asks: the
    // walk's fallbacks dug the bot's own fields out (owner, 2026-11-22,
    // watching: "hes just digging lol"; the log: "dug Tilled", cell after
    // cell, between sowings).
    // Only at or under the feet: a tilled block over the head is in the way
    // out and is dug (2026-11-22: a field's edge over the bot in a hollow,
    // "No room above" four hundred times).
    let feet_layer = w
        .walkers
        .single()
        .ok()
        .map(|p| w.space.origin().query_point(p.0).length() - planet_radius())
        .and_then(|alt| pbd_core::column::layer_at(alt + 0.2));
    if (out.lmb || out.lmb_tap)
        && let (Some(target), Some(fine)) = (w.aim.target, w.fine.as_deref())
        && digging::material_of(fine, &w.save, (target.dig.cell, target.dig.layer))
            == Some(Material::Tilled)
        && feet_layer.is_none_or(|f| target.dig.layer < f + 1)
    {
        out.lmb = false;
        out.lmb_tap = false;
    }
    // Never a hole in a bed under water below the feet, outside a dig (day
    // pass 2026-12-01: a waypoint walk across a shallow sea dug its route
    // into the sand two layers down and drowned in the pit).
    if (out.lmb || out.lmb_tap)
        && !bot.dig_act
        && let (Some(target), Some(fine), Some(f)) = (w.aim.target, w.fine.as_deref(), feet_layer)
        && under_water_bed(
            target.dig.layer,
            f,
            digging::material_of(fine, &w.save, (target.dig.cell, target.dig.layer + 1))
                .is_some_and(|m| m.is_water()),
        )
    {
        out.lmb = false;
        out.lmb_tap = false;
    }
    // Every key an act may hold (Space, A and D were left out, so a held
    // jump never reached the walker: 2026-11-22, the climb out).
    for key in [
        KeyCode::KeyW,
        KeyCode::KeyS,
        KeyCode::KeyA,
        KeyCode::KeyD,
        KeyCode::KeyQ,
        KeyCode::KeyE,
        KeyCode::Space,
        KeyCode::ShiftLeft,
        KeyCode::KeyG,
        // F held on a site's piece strikes it on the beat (`Site`).
        KeyCode::KeyF,
    ] {
        if out.held.contains(&key) {
            hands.keys.press(key);
        } else if hands.keys.pressed(key) {
            hands.keys.release(key);
        }
    }
    for key in out.taps {
        hands.keys.press(key);
        bot.released.push(key);
    }
    // The work stroke goes to the button of the hand in use; a switch of
    // hands lets the other button up first.
    // Never a dig into a site's ground but its own dig pieces
    // (bot-pathfinding 9.4): the stroke at such a block is dropped.
    if (out.lmb || out.lmb_tap)
        && let Some(aim) = w.aim.target
        && !super::bot_build::may_dig((aim.dig.cell, aim.dig.layer as u16))
    {
        out.lmb = false;
        out.lmb_tap = false;
        // The plan never asks for one: a dropped stroke is a bot bug, said
        // as a stall's diagnosis (once a second while it lasts).
        static SAID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let now = w.time.elapsed_secs() as u64;
        if SAID.swap(now, std::sync::atomic::Ordering::Relaxed) != now {
            warn!(
                "BOT_STUCK step=dig detector=off-plan expected=\"a stroke only at a site's dig piece\" observed=\"a stroke at {}/{}, site ground\" cause=\"an act aimed its work stroke off the plan; the stroke was dropped\"",
                aim.dig.cell, aim.dig.layer
            );
        }
    }
    let work = if out.work_right {
        MouseButton::Right
    } else {
        MouseButton::Left
    };
    let other = if out.work_right {
        MouseButton::Left
    } else {
        MouseButton::Right
    };
    if out.lmb {
        if bot.lmb_down && hands.mouse.pressed(other) && !out.rmb_tap {
            hands.mouse.release(other);
        }
        hands.mouse.press(work);
        bot.lmb_down = true;
    } else if bot.lmb_down {
        hands.mouse.release(MouseButton::Left);
        hands.mouse.release(MouseButton::Right);
        bot.lmb_down = false;
    }
    if out.lmb_tap && !out.lmb {
        hands.mouse.press(MouseButton::Left);
        bot.tap_lmb_down = true;
    }
    if out.rmb_tap {
        hands.mouse.press(MouseButton::Right);
        bot.rmb_down = true;
    }
    hands.motion.delta = out.look;
    if out.wheel != 0
        && let Ok(window) = w.windows.single()
    {
        hands.wheel.write(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: -(out.wheel as f32),
            window,
        });
    }
    if out.click.is_some() {
        pending.0 = out.click;
    }
    if let Some(at) = out.pointer
        && let Ok(mut window) = hands.pointer.single_mut()
    {
        window.set_cursor_position(Some(at));
    }
}

/// The panel control `drive` pressed this frame, for [`press_controls`]
/// after the UI's focus pass.
#[derive(Resource, Default)]
pub struct PendingClick(Option<Click>);

/// A pending click lands on its control after the UI's focus pass, as the
/// pointer's press does, so the control's own handler reads it in `Update`.
#[allow(clippy::type_complexity)]
pub fn press_controls(
    mut pending: ResMut<PendingClick>,
    mut controls: Query<(
        &mut Interaction,
        Option<&super::craft::RecipeRow>,
        Option<&super::craft::CraftButton>,
        Option<&super::craft::Well>,
        Option<&super::kitchen::CookPlaque>,
        Option<&super::pack::PackCell>,
        Option<&super::forge::RecipePlaque>,
        Option<&super::mission_tree::Card>,
        Option<&super::map_screen::MapButton>,
        Option<&super::talk::TalkAction>,
        Option<&super::furniture::StoreCoins>,
        Option<&super::path_picker::PathOf>,
        Option<&super::path_picker::PathsButton>,
        (
            Option<&super::survival_panels::BenchRepairPlaque>,
            Option<&super::survival_places::SleepButton>,
            Option<&super::dock::DockButton>,
            Option<&super::ship_builder::BuilderButton>,
        ),
    )>,
) {
    let Some(click) = pending.0.take() else {
        return;
    };
    let mut hit = false;
    for (
        mut interaction,
        row,
        button,
        well,
        cook,
        cell,
        smelt,
        card,
        legend,
        talk,
        coins,
        path_of,
        paths,
        (repair, sleep, dock, builder),
    ) in &mut controls
    {
        let this = match &click {
            Click::Recipe(k) => row.is_some_and(|r| r.0 == *k),
            Click::CraftHand => button.is_some_and(|b| b.0 == "hand"),
            Click::CraftBench => button.is_some_and(|b| b.0 == "workbench"),
            Click::Well(k) => well.is_some_and(|w| {
                w.station == "workbench" && w.role == super::craft::Role::Pick(*k)
            }),
            Click::Cook(code) => cook.is_some_and(|c| &c.0 == code),
            Click::Smelt(code) => smelt.is_some_and(|c| &c.0 == code),
            Click::Cell(k) => cell.is_some_and(|c| c.0 == *k),
            Click::Card(k) => card.is_some_and(|c| c.0 == *k),
            Click::MapLayer(k) => legend.is_some_and(|b| {
                *b == super::map_screen::MapButton::Overlay(super::map_screen::MapOverlay::Layer(
                    *k,
                ))
            }),
            Click::Clear => {
                hit = true;
                false
            }
            Click::Talk(action) => talk.is_some_and(|t| t == action),
            Click::Coins => coins.is_some(),
            Click::Path(branch) => path_of
                .and_then(|p| p.0.as_ref())
                .is_some_and(|(b, open)| b == branch && *open),
            Click::Paths => paths.is_some(),
            Click::Repair => repair.is_some(),
            Click::Sleep(b) => sleep == Some(b),
            Click::Dock(b) => dock == Some(b),
            Click::Builder(b) => builder == Some(b),
        };
        if this {
            *interaction = Interaction::Pressed;
            hit = true;
        } else if *interaction == Interaction::Pressed {
            // The last click's press, left standing (no pointer comes to
            // clear it): cleared, so this click is the only one pressed.
            *interaction = Interaction::None;
        }
    }
    if !hit {
        warn!("showcase: no control for {click:?}");
    }
}

/// One frame of an act.
fn run(
    bot: &mut Bot,
    act: &Act,
    s: &Sight,
    out: &mut Intent,
    commands: &mut Commands,
    stills: Option<&PathBuf>,
) -> Status {
    // Blocks kept for the unstick before an act that can strand the bot,
    // dug on dry ground (owner, 2026-12-01: "Place down blocks to rescue
    // self"); once in five minutes at most, so a dig that cannot is no loop.
    if strands(act)
        && bot.act_s <= s.dt * 1.5
        && bot.injected.is_empty()
        && !feet_wet(s)
        && s.now - bot.blocks_dug_at.unwrap_or(f32::MIN) > 300.0
    {
        let n = blocks_to_gather(blocks_carried(s.slots));
        if n > 0 {
            info!(
                "showcase: {} blocks carried; digging {n} for building out",
                blocks_carried(s.slots)
            );
            bot.blocks_dug_at = Some(s.now);
            let want = blocks_carried(s.slots) + n;
            bot.injected.push_back(Act::Hand("shovel".into()));
            bot.injected
                .push_back(Act::Dig(file::Until::Have("blocks".into(), want), 1));
            return Status::Running;
        }
    }
    // An act out in the world with a panel left open (a failed smelt left
    // the forge's up, and the mining after it stood still ten minutes):
    // Escape first, one step back to the world.
    let in_world = matches!(
        act,
        Act::Walk(_)
            | Act::Away(_)
            | Act::ToMark
            | Act::Swim(_)
            | Act::Seek(_)
            | Act::Shore
            | Act::Fresh
            | Act::DeepShore
            | Act::Hunt(..)
            | Act::Fish(_)
            | Act::Chop(_)
            | Act::Dig(..)
            | Act::Mine(..)
            | Act::Till(_)
            | Act::Plant(_)
            | Act::Pick(_)
            | Act::PickUp(_)
            | Act::Harvest(_)
            | Act::Tame(_)
            | Act::Talk(_)
            | Act::Trade(..)
            | Act::Job
            | Act::Furniture(_)
            | Act::Pen
            | Act::Lead(_)
            | Act::Collect(_)
    );
    // Not while making room in the pack, nor while fetching an item from it
    // (it opened it on purpose; 2026-11-21: food for a woolback fetched for
    // a quarter of an hour, the pack shut by this the frame it opened).
    // A panel up past eight seconds in an act out in the world, with a
    // pack move or a store left mid-step by a caller that let go of it (a
    // climb out's block select, a hunt's re-select): the move forgotten and
    // the panel shut (2026-11-30: the pack open minutes on a chop and a
    // hunt, no select running).
    let panel_up = s.screen != Screen::Playing && s.screen != Screen::Dead;
    bot.off_play_s = if in_world && panel_up {
        bot.off_play_s + s.dt
    } else {
        0.0
    };
    if stale_panel(bot.off_play_s) {
        bot.sel = (0, 0.0);
        bot.room = (0, 0.0);
    }
    if in_world
        && bot.room.0 == 0
        && bot.sel.0 == 0
        && matches!(
            s.screen,
            Screen::Pack
                | Screen::Forge
                | Screen::Kitchen
                | Screen::Missions
                | Screen::Map
                | Screen::Guide
                | Screen::Breeding
        )
    {
        if (bot.act_s % 0.6) < s.dt * 1.5 {
            out.taps.push(KeyCode::Escape);
        }
        return Status::Running;
    }
    match act {
        Act::Wait(secs) => {
            if bot.act_s >= *secs {
                Status::Done
            } else {
                Status::Running
            }
        }
        Act::Away(metres) => {
            let from = *bot.away_from.get_or_insert(s.feet);
            let gone = from.normalize_or(Vec3::Y).distance(s.up) * planet_radius();
            if gone >= *metres {
                bot.away_from = None;
                return Status::Done;
            }
            let reached = bot
                .away_to
                .is_none_or(|to| tangent(to - s.feet, s.up).length() < 2.0);
            if reached || bot.phase_s > 12.0 {
                // Straight on away from where the act began, 25 m a leg; a
                // leg held 12 s turns 60 degrees (2026-11-23: a dry cell
                // nearby each time, any way, wandered 8 minutes and never
                // got 80 m off).
                // Toward the map's nearest fresh water while `Fresh` looks.
                let out_dir = match bot.fresh_toward {
                    Some(d) if bot.fresh => tangent(d * planet_radius() - s.feet, s.up),
                    _ => tangent(s.feet - from, s.up),
                };
                let out_dir = if out_dir.length() > 3.0 {
                    out_dir.normalize()
                } else {
                    s.heading
                };
                let turn = if reached {
                    0.0
                } else {
                    std::f32::consts::FRAC_PI_3
                };
                let dir = Quat::from_axis_angle(s.up, turn) * out_dir;
                let ahead = (s.feet.normalize_or(s.up) * planet_radius() + dir * 25.0).normalize();
                let to = ahead * (planet_radius() + surface_height(ahead).max(0.0));
                bot.away_to = Some(if surface_height(ahead) < 0.0 {
                    dry_ground(s)
                } else {
                    to
                });
                bot.phase_s = 0.0;
            }
            if let Some(to) = bot.away_to {
                bot.walk_to(s, out, to, 1.5);
            }
            Status::Running
        }
        Act::Use => {
            if bot.phase == 0 && bot.act_s > 0.4 {
                out.rmb_tap = true;
                bot.next_phase();
            }
            if bot.phase == 1 && bot.phase_s > 0.6 {
                Status::Done
            } else {
                Status::Running
            }
        }
        Act::Hour(hour) => {
            // Waited out in the world, the pack shut (Day pass 2: the night
            // waited with the pack open after a drink).
            if s.screen == Screen::Pack && (bot.act_s % 0.6) < s.dt * 1.5 {
                out.taps.push(KeyCode::Escape);
            }
            if hour_reached(*hour, s.hour) {
                Status::Done
            } else {
                Status::Running
            }
        }
        Act::Look(yaw, pitch, secs) => {
            let (heading, from_pitch, _) = *bot.look_goal.get_or_insert((
                Quat::from_axis_angle(s.up, -yaw.to_radians()) * s.heading,
                s.pitch,
                0.0,
            ));
            let k = (bot.act_s / secs.max(0.05)).min(1.0);
            let k = k * k * (3.0 - 2.0 * k);
            let target = s.heading.slerp(heading, k.min(1.0));
            let p = from_pitch + (pitch.to_radians() - from_pitch) * k;
            bot.steer(s, out, target, p);
            let there = k >= 1.0 && bot.steer(s, out, heading, pitch.to_radians());
            if there || bot.act_s > secs + 2.0 {
                Status::Done
            } else {
                Status::Running
            }
        }
        Act::Walk(secs) => {
            out.held.insert(KeyCode::KeyW);
            bot.steer(s, out, s.heading, -0.08);
            let (anchor, since) = *bot.walk_anchor.get_or_insert((s.feet, s.now));
            if s.feet.distance(anchor) > 0.8 {
                bot.walk_anchor = Some((s.feet, s.now));
            } else if s.now - since > 0.8 && ((s.now - since) % 0.8) < s.dt * 1.5 {
                out.taps.push(KeyCode::Space);
            }
            if bot.act_s >= *secs {
                Status::Done
            } else {
                Status::Running
            }
        }
        Act::Hand(name) => hand(bot, name, s, out),
        Act::Select(name) => {
            let name = name.clone();
            bot.select(s, out, &|item| wanted(&name, item))
        }
        // Room in the pack first: a dig's blocks, a harvest's produce and
        // seed (2026-11-22: "No room in the pack" on the chili field).
        Act::Dig(..) | Act::Mine(..) | Act::Harvest(_) | Act::Chop(_) if bot.make_room(s, out) => {
            Status::Running
        }
        Act::Chop(until) => chop(bot, until, s, out),
        Act::Dig(until, depth) => dig(bot, until, *depth, s, out),
        Act::Mine(until, depth) => mine(bot, until, *depth, s, out),
        Act::Focus(id) => focus(bot, id, s, out),
        Act::Craft(code, times) => craft(bot, code, *times, s, out),
        Act::Place(name) => place(bot, name, s, out),
        Act::Bench(code, times) => station(bot, Material::Workbench, code, *times, s, out),
        Act::Cook(code, times) => station(bot, Material::Campfire, code, *times, s, out),
        Act::Smelt(code, times) => station(bot, Material::Forge, code, *times, s, out),
        Act::Repair => station(bot, Material::Workbench, REPAIR, 1, s, out),
        Act::UseAt(name) => use_at(bot, name, s, out),
        Act::Site(max_s) => site(bot, *max_s, s, out),
        Act::Build(goal) => build::act(bot, goal, s, out),
        Act::Basin(max_s) => basin(bot, *max_s, s, out),
        Act::Deposit => deposit(bot, s, out),
        Act::Fell(cell) => fell(bot, *cell, s, out),
        // Stand on the yard's origin cell: the aerial view looks down on the
        // feet, so its aim is the origin.
        // A new plan for the cell the aerial view aims at, and where the bot
        // stood and looked to aim there.
        Act::Level(mode) if mode == "replan" => {
            if let Ok(mut l) = super::construction::YARD_LEVEL.lock() {
                *l = None;
            }
            bot.level_pose = Some((s.feet, s.heading, s.pitch));
            Status::Done
        }
        // Keep the plan the search found, to aim at it later.
        Act::Level(mode) if mode == "keep" => {
            bot.level_target = super::construction::YARD_LEVEL
                .lock()
                .ok()
                .and_then(|l| l.clone());
            match &bot.level_target {
                Some(t) => {
                    info!("showcase: level: keeping cell {} turn {}", t.0, t.1);
                    Status::Done
                }
                None => Status::Fail("no plan to keep".into()),
            }
        }
        // From the cell the aerial view aimed at after a replan, how the aim
        // stands from the feet; then the place to stand so it aims at the
        // kept plan's origin, and that plan made the one to level.
        Act::Level(mode) if mode == "target" => {
            let (Some(kept), Some((feet, heading, pitch))) =
                (bot.level_target.clone(), bot.level_pose)
            else {
                return Status::Fail("no kept plan or no aimed pose".into());
            };
            let Some(aimed) = super::construction::YARD_LEVEL
                .lock()
                .ok()
                .and_then(|l| l.as_ref().map(|l| l.0))
            else {
                return Status::Running;
            };
            let (Some(a), Some(t)) = (
                pbd_core::cell_key::key_direction(aimed),
                pbd_core::cell_key::key_direction(kept.0),
            ) else {
                return Status::Fail("no cell directions".into());
            };
            let r = feet.length();
            let offset = feet - a * r;
            let stand = (t * r + offset).normalize() * r;
            info!(
                "showcase: level: aimed {aimed}, {:.1} m from the feet; standing {:.1} m from here to aim at {}",
                offset.length(),
                tangent(stand - s.feet, s.up).length(),
                kept.0
            );
            bot.level_pose = Some((stand, heading, pitch));
            if let Ok(mut l) = super::construction::YARD_LEVEL.lock() {
                *l = Some(kept);
            }
            Status::Done
        }
        // Back where the plan was aimed from, looking the same way, so the
        // aerial view aims at the same cell.
        Act::Level(mode) if mode == "stand" => {
            let Some((feet, heading, pitch)) = bot.level_pose else {
                return Status::Fail("no plan's place to stand on".into());
            };
            if bot.act_s > 60.0 {
                return Status::Fail("never reached the plan's place".into());
            }
            if bot.phase == 0 {
                if tangent(feet - s.feet, s.up).length() < 0.3
                    || bot.walk_to(s, out, feet, 0.25) == Walked::There
                {
                    bot.next_phase();
                }
                return Status::Running;
            }
            if bot.steer(s, out, heading, pitch) && bot.phase_s > 0.5 {
                info!("showcase: level: back where the plan was aimed from");
                return Status::Done;
            }
            Status::Running
        }
        Act::Level(mode) => level(bot, mode == "raise", s, out),
        Act::Pillar(blocks) => {
            // Standing still on purpose: no rescue (run 7: the rescue moved
            // the bot off its pillar before the leap).
            bot.held_anchor = None;
            let altitude = s.feet.length() - planet_radius();
            // On a bank over the deep water found, already as high as the
            // pillar would stand: the bank is the pillar (run 9).
            if bot.deep_water.is_some() && bot.pillar_from.is_none() && altitude >= *blocks as f32 {
                info!("showcase: pillar: the bank stands {altitude:.1} m over the sea; no pillar");
                return Status::Done;
            }
            let from = *bot.pillar_from.get_or_insert(altitude);
            if pillar_done(from, altitude, *blocks) {
                info!(
                    "showcase: pillar: {:.1} m up in {:.0} s",
                    altitude - from,
                    bot.act_s
                );
                bot.pillar_from = None;
                return Status::Done;
            }
            if bot.act_s > 30.0 + 10.0 * *blocks as f32 {
                bot.pillar_from = None;
                return Status::Fail(format!(
                    "pillar of {blocks} only {:.1} m up",
                    altitude - from
                ));
            }
            // The build half of the climb, every second of it.
            if bot.climb_s > 6.0 {
                bot.climb_s -= 6.0;
            }
            bot.climb(s, out);
            Status::Running
        }
        Act::DeepShore => match bot.phase {
            0 => match deep_shore(s) {
                Some((water, stand)) => {
                    bot.deep_water = Some(water);
                    bot.goal = Some(Goal::Point(water, stand));
                    bot.next_phase();
                    Status::Running
                }
                None => Status::Fail("no shore beside deep water within 600 m".into()),
            },
            1 => {
                let Some(Goal::Point(_, stand)) = bot.goal else {
                    return Status::Fail("lost the shore".into());
                };
                if bot.walk_to(s, out, stand, 0.8) == Walked::There {
                    bot.next_phase();
                }
                Status::Running
            }
            _ => {
                let Some(Goal::Point(water, _)) = bot.goal else {
                    return Status::Fail("lost the shore".into());
                };
                let toward = tangent(water - s.feet, s.up);
                if bot.steer(s, out, toward, -0.15) || bot.phase_s > 3.0 {
                    info!(
                        "showcase: DEEP_SHORE standing {:.1} m above the sea, water {:.1} m off, {:.1} m deep",
                        s.feet.length() - planet_radius(),
                        toward.length(),
                        -surface_height(water.normalize())
                    );
                    bot.goal = None;
                    Status::Done
                } else {
                    Status::Running
                }
            }
        },
        Act::StepOff(to) => {
            bot.held_anchor = None;
            let way = *bot.leap_way.get_or_insert_with(|| {
                let water = match bot.deep_water {
                    Some(w) => tangent(w - s.feet, s.up),
                    None => shore(s, false).map_or_else(
                        || tangent(s.feet - dry_ground(s), s.up),
                        |(water, _)| tangent(water - s.feet, s.up),
                    ),
                };
                let water = water.normalize_or(s.heading);
                if to == "land" {
                    // Off the side whose dry ground lies lowest three metres
                    // out (run 11: straight inland from the bank, the ground
                    // rose and the 12 m pillar dropped only 3.8 m).
                    lowest_dry_way(s).unwrap_or(-water)
                } else {
                    water
                }
            });
            // Walked until the drop is seen and over (run 11: the dry
            // step-off from a 7.7 m pillar did not fall in a fixed 3 s): the
            // fall counts from two metres down, and is over once the feet
            // have gone no lower for a second; 15 s without one fails.
            let altitude = s.feet.length() - planet_radius();
            let (from, low, low_s) = bot.step_fall.get_or_insert((altitude, altitude, bot.act_s));
            if altitude < *low - 0.05 {
                *low = altitude;
                *low_s = bot.act_s;
            }
            let (from, low, low_s) = (*from, *low, *low_s);
            let fell = from - low;
            if fell > 2.0 && bot.act_s - low_s > 1.0 {
                info!("showcase: step off: fell {fell:.1} m (from {from:.1} m to {low:.1} m)");
                bot.leap_way = None;
                bot.deep_water = None;
                bot.step_fall = None;
                return Status::Done;
            }
            if bot.act_s > 15.0 {
                bot.leap_way = None;
                bot.deep_water = None;
                bot.step_fall = None;
                return Status::Fail(format!("step off: no drop in 15 s ({fell:.1} m)"));
            }
            // Once falling, the keys are let go: the edge is passed.
            if fell > 2.0 {
                return Status::Running;
            }
            bot.steer(s, out, way, 0.0);
            out.held.insert(KeyCode::KeyW);
            // At a run, no jump (run 9: at a walk the fall came down beside
            // the pillar, over the shallow cell before the deep one): the
            // drop is the same, only the way out is longer.
            out.held.insert(KeyCode::ShiftLeft);
            Status::Running
        }
        Act::Leap(to) => {
            let way = *bot.leap_way.get_or_insert_with(|| {
                let water = shore(s, false).map_or_else(
                    || tangent(s.feet - dry_ground(s), s.up),
                    |(water, _)| tangent(water - s.feet, s.up),
                );
                let water = water.normalize_or(s.heading);
                if to == "land" { -water } else { water }
            });
            if bot.act_s > 3.0 {
                bot.leap_way = None;
                return Status::Done;
            }
            bot.steer(s, out, way, 0.0);
            out.held.insert(KeyCode::KeyW);
            out.held.insert(KeyCode::ShiftLeft);
            if bot.act_s < 0.3 {
                out.taps.push(KeyCode::Space);
            }
            Status::Running
        }
        Act::Map(secs) => match bot.phase {
            0 => {
                if s.screen != Screen::Map {
                    out.taps.push(KeyCode::KeyM);
                }
                bot.next_phase();
                Status::Running
            }
            1 if bot.phase_s > *secs => {
                if s.screen == Screen::Map {
                    out.taps.push(KeyCode::KeyM);
                }
                bot.next_phase();
                Status::Running
            }
            2 if bot.phase_s > 0.4 => Status::Done,
            _ => Status::Running,
        },
        Act::Mark(metres) => mark(bot, *metres, None, s, out),
        Act::MarkFire => match bot.stations(s, Material::Campfire) {
            Some((_, _, at)) => mark(bot, 0.0, Some(at), s, out),
            None => Status::Fail("no campfire to mark".into()),
        },
        Act::MapGoal(layer, class) => map_goal(bot, layer, class, s, out),
        Act::ToMark => match super::map_screen::marks_of(s.save).last().copied() {
            None => Status::Fail("no mark on the map".into()),
            Some(mark) => to_mark(bot, mark, s, out),
        },
        Act::Swim(kind) => swim(bot, kind, s, out),
        Act::Shore | Act::Fresh => match bot.phase {
            0 => {
                bot.fresh = matches!(act, Act::Fresh);
                match shore(s, bot.fresh) {
                    Some((water, stand)) => {
                        bot.goal = Some(Goal::Point(water, stand));
                        bot.next_phase();
                        Status::Running
                    }
                    // No river or lake in the ground loaded round here: walk on
                    // and look again, five times (2026-11-21: the fresh-water
                    // shot failed at once on a coast with none near).
                    None if bot.fresh && bot.fresh_walks < 20 && bot.injected.is_empty() => {
                        bot.fresh_walks += 1;
                        if bot.fresh_toward.is_none() || bot.fresh_live {
                            // The map's river, else the live ground's water
                            // behind a bank too high to drink from (day pass
                            // 2026-12-01: a river in a gorge 40 m off, the
                            // map's search none, and the walk went 200 m
                            // the other way): along to where a bank is low.
                            let map = map_fresh_water(s.up);
                            bot.fresh_live = map.is_none();
                            bot.fresh_toward = map.or_else(|| live_fresh_water(s));
                        }
                        let off = bot
                            .fresh_toward
                            .map(|d| d.angle_between(s.up) * planet_radius());
                        // Five walks on with no water on the map either.
                        if off.is_none() && bot.fresh_walks > 5 {
                            return Status::Fail("no river or lake found".into());
                        }
                        info!(
                            "showcase: no river or lake loaded near; walking on ({} of 20), the map's nearest {}",
                            bot.fresh_walks,
                            off.map_or("none".to_string(), |m| format!("{m:.0} m off"))
                        );
                        let leg = off.map_or(200.0, |m| (m - 30.0).clamp(40.0, 300.0));
                        bot.injected.push_back(file::Act::Away(leg));
                        Status::Running
                    }
                    None if bot.fresh => Status::Fail("no river or lake found".into()),
                    None => Status::Fail("no sea within 900 m".into()),
                }
            }
            1 => {
                let Some(Goal::Point(_, stand)) = bot.goal else {
                    return Status::Fail("lost the shore".into());
                };
                if bot.walk_to(s, out, stand, 1.2) == Walked::There {
                    if feet_wet(s) {
                        if let Some(Goal::Point(water, stand)) = bot.goal {
                            info!("showcase: standing in water at the shore; two metres inland");
                            bot.goal = Some(Goal::Point(water, inland(stand, water, s.up, 2.0)));
                        }
                    } else {
                        bot.next_phase();
                    }
                }
                Status::Running
            }
            _ => {
                let Some(Goal::Point(water, stand)) = bot.goal else {
                    return Status::Fail("lost the shore".into());
                };
                let toward = tangent(water - stand, s.up);
                if bot.steer(s, out, toward, -0.15) || bot.phase_s > 3.0 {
                    bot.drink_water = Some(water);
                    Status::Done
                } else {
                    Status::Running
                }
            }
        },
        Act::Fish(until) => fish(bot, until, s, out),
        Act::Seek(kind) => seek(bot, kind, s, out),
        // A click and the wheel by name too: the left button's tap (a hit),
        // and one notch of the wheel up or down (the sleep picker's hours).
        Act::Tap(key) if key == "Click" => {
            out.lmb_tap = true;
            Status::Done
        }
        // The hours picker's - and + pressed with the pointer, as a player
        // clicks them.
        Act::Tap(key) if key == "Less" || key == "More" => {
            out.click = Some(Click::Sleep(if key == "Less" {
                super::survival_places::SleepButton::Less
            } else {
                super::survival_places::SleepButton::More
            }));
            Status::Done
        }
        // The pump house's buttons and the ship builder's, pressed as the
        // pointer presses them (`Dock:Flood`, `Builder:Lay`, `Builder:Drop`, `Builder:Entry2`).
        Act::Tap(key) if key.starts_with("Dock:") || key.starts_with("Builder:") => {
            use super::dock::DockButton;
            use super::ship_builder::BuilderButton;
            use pbd_core::building::dock::Action;
            let click = match key.as_str() {
                "Dock:Flood" => Click::Dock(DockButton::Act(Action::Flood)),
                "Dock:Drain" => Click::Dock(DockButton::Act(Action::Drain)),
                "Dock:OpenGate" => Click::Dock(DockButton::Act(Action::OpenGate)),
                "Dock:ShutGate" => Click::Dock(DockButton::Act(Action::ShutGate)),
                "Builder:Lay" => Click::Builder(BuilderButton::Lay),
                "Builder:Drop" => Click::Builder(BuilderButton::Drop),
                // An entry of the open design list: `Builder:Entry2`.
                k if k.starts_with("Builder:Entry") => match k["Builder:Entry".len()..].parse() {
                    Ok(i) => Click::Builder(BuilderButton::Entry(i)),
                    Err(_) => return Status::Fail(format!("no button named {key}")),
                },
                _ => return Status::Fail(format!("no button named {key}")),
            };
            out.click = Some(click);
            Status::Done
        }
        // Shift and the wheel together: a ghost turned a step.
        Act::Tap(key) if key == "TurnUp" || key == "TurnDown" => {
            out.held.insert(KeyCode::ShiftLeft);
            out.wheel = if key == "TurnUp" { -1 } else { 1 };
            Status::Done
        }
        Act::Tap(key) if key == "WheelUp" || key == "WheelDown" => {
            // The wheel turns the other way to the notch (`hands.wheel`).
            out.wheel = if key == "WheelUp" { -1 } else { 1 };
            Status::Done
        }
        Act::Tap(key) => match key_named(key) {
            Some(code) => {
                out.taps.push(code);
                Status::Done
            }
            None => Status::Fail(format!("no key named {key}")),
        },
        // `Shift+W`: several keys held together (a sprint).
        Act::SwimOut(metres) => {
            let from = *bot.swim_from.get_or_insert(s.feet);
            let (last, last_at) = *bot.swim_last.get_or_insert((from, s.now));
            let step = tangent(s.feet - last, s.up).length();
            // Metres the missions count: over the sea floor a metre down,
            // the feet under the sea's level (`missions::watch`). A walk on
            // land is not swimming, and five seconds without a swum metre
            // turns the swimmer.
            let swimming = swum_here(surface_height(s.up), s.feet.length() - planet_radius());
            if !swimming {
                bot.swim_last = Some((s.feet, last_at));
            }
            if swimming && step >= 1.0 {
                bot.swim_path += step.min(3.0);
                bot.swim_last = Some((s.feet, s.now));
            } else if s.now - last_at > 5.0 {
                // Aground or held: toward the deepest water round about,
                // not back the way that held (a blind turn walked it inland
                // and off banks, run 9).
                if let Some(way) = bot.swim_way {
                    bot.swim_way = Some(deepest_way(s, Some(way)));
                }
                info!(
                    "showcase: swim out: held {:.0} s at {:.0} m swum; toward deeper water",
                    s.now - last_at,
                    bot.swim_path
                );
                bot.swim_last = Some((s.feet, s.now));
            }
            let gone = bot.swim_path;
            if gone >= *metres || bot.act_s > 300.0 {
                info!("showcase: swim out: {gone:.0} m in {:.0} s", bot.act_s);
                bot.swim_from = None;
                bot.swim_way = None;
                bot.swim_last = None;
                bot.swim_path = 0.0;
                return Status::Done;
            }
            // Away from the land, read once at the start and held (read
            // again each few seconds, the way flipped between two banks and
            // the swimmer went back and forth over three metres).
            let away = *bot.swim_way.get_or_insert_with(|| {
                // From the standing place out over the water's edge.
                // Toward the deepest water round about (run 9: straight off
                // the land ran aground on a bank across a bay).
                deepest_way(s, None)
            });
            bot.steer(s, out, away, 0.0);
            // Space a third of each second, as `Swim` does: held all the time
            // it lifts the feet out of the water the missions count.
            if (bot.act_s % 1.0) < 0.35 {
                out.held.insert(KeyCode::Space);
            }
            out.held.insert(KeyCode::KeyW);
            Status::Running
        }
        Act::Dive(secs) => {
            let from = *bot.dive_from.get_or_insert(bot.deaths);
            if bot.deaths > from || s.screen == Screen::Dead {
                info!("showcase: dive: drowned, and back");
                bot.dive_from = None;
                bot.swim_way = None;
                return Status::Done;
            }
            if bot.act_s > *secs {
                bot.dive_from = None;
                bot.swim_way = None;
                return Status::Done;
            }
            // Not over water 2 m deep (a run resumed on land, or a swim that
            // ended in the shallows): to the sea's edge and out first, as a
            // player wades in to dive (run 9), at most twice.
            if dive_needs_sea(surface_height(s.up), feet_wet(s)) && bot.dive_outs < 2 {
                bot.dive_outs += 1;
                info!("showcase: dive: not over deep water; to the shore and out first");
                bot.injected.push_back(file::Act::Shore);
                bot.injected.push_back(file::Act::SwimOut(30.0));
                return Status::Running;
            }
            // Still near the top after eight seconds (held on a shelf the
            // ground's own height does not show, run 9: 1.1 m under for
            // minutes, the breath never spent): on toward deeper water.
            let altitude = s.feet.length() - planet_radius();
            if dive_swims_out(surface_height(s.up)) || (bot.act_s > 8.0 && altitude > -1.6) {
                let way = *bot.swim_way.get_or_insert_with(|| deepest_way(s, None));
                bot.steer(s, out, way, 0.0);
                out.held.insert(KeyCode::KeyW);
            } else if (bot.act_s % 5.0) < s.dt {
                info!(
                    "showcase: dive: letting go, {:.1} m under the surface",
                    -(s.feet.length() - planet_radius())
                );
            }
            Status::Running
        }
        Act::Hold(key, secs) => match key.split('+').map(key_named).collect::<Option<Vec<_>>>() {
            Some(codes) if bot.act_s < *secs => {
                out.held.extend(codes);
                Status::Running
            }
            Some(_) => Status::Done,
            None => Status::Fail(format!("no key named {key}")),
        },
        Act::Till(n) => till(bot, *n, s, out),
        Act::Plant(n) => plant(bot, *n, s, out),
        Act::Pick(n) => pick(bot, *n, s, out),
        Act::PickUp(until) => pick_up(bot, until, s, out),
        Act::Harvest(n) => harvest(bot, *n, s, out),
        Act::Tame(species) => tame(bot, species, s, out),
        Act::Talk(n) => talk(bot, *n, s, out),
        Act::Trade(sell, buy) => trade(bot, *sell, *buy, s, out),
        Act::Job => job(bot, s, out),
        Act::Furniture(what) => furniture(bot, what, s, out),
        Act::Pen => pen(bot, s, out),
        Act::Lead(species) => lead(bot, species, s, out),
        Act::Collect(species) => collect(bot, species, s, out),
        Act::Eat(name) => eat(bot, name, s, out),
        Act::Path(branch) => path(bot, branch, s, out),
        Act::Empty => empty_hand(bot, s, out),
        Act::Revive => revive(bot, s, out),
        Act::Hunt(species, until) => hunt(bot, species, until, s, out),
        Act::Drink(n) => {
            // Up to the water's edge first: on, looking down, until F would
            // drink (a bank a step above the water is out of reach).
            // Overnight 4: the walk on to the edge went off a high bank into
            // the channel and stood on the bed, eyes under, through the
            // sips. Looking steeply down finds the water from the bank, the
            // walk stops the moment the feet are wet, and a body with its
            // eyes under holds up for air while it drinks.
            // Overnight 6: the walk on still slid off the bank into the
            // pool and drank eyes under. Now it stands on the bank, looks
            // at the water the shore act found, and steps on only while
            // that water is out of reach and the feet are dry; eyes under,
            // it backs out before it sips.
            // An empty hand first: F drinks only with nothing held, and the
            // unstick's build leaves a block in hand (day pass 2026-12-01:
            // stood in a river, a block selected, no drink offered).
            if bot.phase == 0
                && (s.tools.held().is_some() || s.slots.get(s.slots.selected()).is_some())
            {
                return match empty_hand(bot, s, out) {
                    Status::Fail(e) => Status::Fail(e),
                    _ => Status::Running,
                };
            }
            // The water the shore act found out of reach after 10 s (day
            // pass 2026-12-01: the walk there built itself out of a ditch
            // twice and ended beside a swamp pool, a metre off, while the
            // bot looked at the river 40 m on): the nearest water by the
            // feet instead, once.
            if bot.phase == 0 && bot.act_s > 10.0 && !s.can_drink && !bot.drink_retarget {
                bot.drink_retarget = true;
                if let Some(w) = live_water_near(s, 5.0) {
                    info!(
                        "showcase: drink: water {:.1} m off by the feet; looking at it",
                        tangent(w - s.feet, s.up).length()
                    );
                    bot.drink_water = Some(w);
                }
            }
            let near = bot.drink_water.map(|w| tangent(w - s.feet, s.up).length());
            let step = drink_step(s.can_drink, feet_wet(s), eye_wet(s), near);
            if step.rise {
                out.held.insert(KeyCode::Space);
            }
            if step.back {
                out.held.insert(KeyCode::KeyS);
            }
            if let Some(w) = bot.drink_water {
                bot.aim_at(s, out, w);
            }
            if bot.phase == 0 {
                if step.drink {
                    bot.next_phase();
                } else {
                    if step.forward {
                        out.held.insert(KeyCode::KeyW);
                    }
                    if bot.drink_water.is_none() {
                        bot.steer(s, out, s.heading, DRINK_PITCH);
                    }
                    if bot.act_s > 25.0 {
                        return Status::Fail("no water in reach to drink".into());
                    }
                }
                return Status::Running;
            }
            // A sip only where F would drink: the tap waits, the aim held on
            // the water, while the prompt is not up (the Day pass 2 pool).
            let gap = 1.5;
            if drink_tap_due(
                s.can_drink,
                bot.drink_taps,
                *n,
                bot.phase_s - bot.drink_tap_at,
                gap,
            ) {
                out.taps.push(KeyCode::KeyF);
                bot.drink_taps += 1;
                bot.drink_tap_at = bot.phase_s;
                if bot.drink_taps == 1 && bot.stilled.insert("drink") {
                    bot.want_still = true;
                }
            }
            if bot.drink_taps >= *n && bot.phase_s - bot.drink_tap_at > gap {
                bot.drink_water = None;
                Status::Done
            } else if bot.phase_s > gap * (*n as f32 + 1.0) + 20.0 {
                Status::Fail(format!("drink: {} of {n} sips in reach", bot.drink_taps))
            } else {
                Status::Running
            }
        }
        Act::Missions(secs) => match bot.phase {
            0 => {
                if s.screen != Screen::Missions {
                    out.taps.push(KeyCode::KeyO);
                }
                bot.next_phase();
                Status::Running
            }
            1 if bot.phase_s > 2.0 && bot.stilled.insert("missions") => {
                bot.want_still = true;
                Status::Running
            }
            1 if bot.phase_s > *secs => {
                if s.screen == Screen::Missions {
                    out.taps.push(KeyCode::KeyO);
                }
                bot.next_phase();
                Status::Running
            }
            2 if bot.phase_s > 0.4 => Status::Done,
            _ => Status::Running,
        },
        // A stack of the ground's own blocks into the nearest chest, through
        // the pack's chest panel, as `make_room` stores junk.
        Act::Store => {
            if bot.phase == 0 {
                bot.store_now = true;
                bot.next_phase();
                Status::Running
            } else if bot.make_room(s, out) {
                Status::Running
            } else if bot.store_now {
                bot.store_now = false;
                Status::Fail("nothing to store, or no chest".into())
            } else {
                Status::Done
            }
        }
        // The pack cleared of the ground's own blocks, a stack at a time:
        // picked up and let go off the panels (`drop-and-trash` design 3).
        Act::Declutter => {
            let junk = |item: Item| {
                matches!(
                    item,
                    Item::Block(
                        Material::Sand
                            | Material::Dirt
                            | Material::Grass
                            | Material::Soil
                            | Material::DryGrass
                            | Material::JungleGrass
                            | Material::DesertSand
                            | Material::Stone
                            | Material::Rock
                    )
                )
            };
            let next = (0..CARRIED).find(|&k| s.slots.get(k).is_some_and(|st| junk(st.item)));
            match bot.phase {
                0 => {
                    if s.screen != Screen::Pack {
                        out.taps.push(KeyCode::Tab);
                    }
                    bot.next_phase();
                    Status::Running
                }
                1 if bot.phase_s > 0.6 => match next {
                    Some(k) if s.screen == Screen::Pack => {
                        out.click = Some(Click::Cell(k));
                        out.lmb_tap = true;
                        bot.next_phase();
                        Status::Running
                    }
                    Some(_) => {
                        bot.phase = 0;
                        Status::Running
                    }
                    None => {
                        if s.screen == Screen::Pack {
                            out.taps.push(KeyCode::Tab);
                        }
                        bot.phase = 4;
                        bot.phase_s = 0.0;
                        Status::Running
                    }
                },
                2 if bot.phase_s > 0.3 => {
                    out.pointer = Some(Vec2::new(6.0, 300.0));
                    bot.next_phase();
                    Status::Running
                }
                3 if bot.phase_s > 0.3 => {
                    // The cell's press let go first (2026-11-23: one stack
                    // dropped, then the cell left pressed kept every click
                    // after it off the background).
                    out.pointer = Some(Vec2::new(6.0, 300.0));
                    out.click = Some(Click::Clear);
                    out.lmb_tap = true;
                    bot.phase = 1;
                    bot.phase_s = 0.0;
                    Status::Running
                }
                4 if bot.phase_s > 0.4 => Status::Done,
                _ if bot.act_s > 60.0 => Status::Fail("the pack never cleared".into()),
                _ => Status::Running,
            }
        }
        Act::Pack(secs) => match bot.phase {
            0 => {
                if s.screen != Screen::Pack {
                    out.taps.push(KeyCode::Tab);
                }
                bot.next_phase();
                Status::Running
            }
            1 if bot.phase_s > 1.0 && bot.stilled.insert("pack") => {
                bot.want_still = true;
                Status::Running
            }
            1 if bot.phase_s > *secs => {
                if s.screen == Screen::Pack {
                    out.taps.push(KeyCode::Tab);
                }
                bot.next_phase();
                Status::Running
            }
            2 if bot.phase_s > 0.4 => Status::Done,
            _ => Status::Running,
        },
        Act::Still => {
            still(bot, commands, stills);
            Status::Done
        }
        Act::Burst(n) => {
            out.lmb = true;
            still(bot, commands, stills);
            bot.phase += 1;
            if bot.phase >= *n {
                Status::Done
            } else {
                Status::Running
            }
        }
    }
}

/// A still into `--showcase-stills`' directory, if it names one.
fn still(bot: &mut Bot, commands: &mut Commands, stills: Option<&PathBuf>) {
    bot.want_still = false;
    if let Some(dir) = stills {
        bot.still += 1;
        let path = dir.join(format!("{:02}-shot{:02}.png", bot.still, bot.shot + 1));
        info!("SHOWCASE_STILL {}", path.display());
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(bevy::render::view::screenshot::save_to_disk(path));
    }
}

fn hand(bot: &mut Bot, name: &str, s: &Sight, out: &mut Intent) -> Status {
    let Some(want) = tool_named(name) else {
        return Status::Fail(format!("no tool called {name}"));
    };
    if let Some(tool) = want
        && !s.tools.tools().contains(&tool)
    {
        return Status::Fail(format!("no {name} owned"));
    }
    match bot.phase {
        0 => {
            if s.tools.held() == want {
                return Status::Done;
            }
            // The wheel opens only in play: a station's panel left up by a
            // failed bench act is shut first (2026-11-30: "the picker never
            // showed the shovel" with the forge's panel open).
            if s.screen != Screen::Playing {
                if (bot.phase_s % 0.6) < s.dt * 1.5 {
                    out.taps.push(KeyCode::Escape);
                }
                return Status::Running;
            }
            out.held.insert(KeyCode::KeyG);
            bot.next_phase();
            Status::Running
        }
        1 => {
            out.held.insert(KeyCode::KeyG);
            if s.picking && s.picker == want {
                if bot.phase_s > 0.35 {
                    bot.next_phase();
                }
            } else if s.picking && bot.phase_s > 0.22 {
                out.wheel = 1;
                bot.phase_s = 0.0;
            }
            // A missed turn of the wheel: let G go and pick again.
            if bot.phase_s > 4.0 {
                bot.phase = 0;
                bot.phase_s = 0.0;
            }
            if bot.act_s > 20.0 {
                return Status::Fail(format!("the picker never showed the {name}"));
            }
            Status::Running
        }
        _ => {
            if s.tools.held() == want {
                Status::Done
            } else if bot.phase_s > 0.5 {
                bot.phase = 0;
                Status::Running
            } else {
                Status::Running
            }
        }
    }
}

/// Work trees for logs: the nearest one with wood left, walked up to, its
/// trunk aimed at and the button held until a log comes.
fn chop(bot: &mut Bot, until: &Until, s: &Sight, out: &mut Intent) -> Status {
    if bot.until_met(s, until) {
        return Status::Done;
    }
    let by_axe = s.tools.held() == Some(Tool::Axe);
    let Some(Goal::Tree(key)) = bot.goal else {
        // The nearest tree that gives.
        let toward = s.feet.normalize_or(Vec3::Y);
        let cos = (60.0 / planet_radius()).cos();
        let mut best: Option<(u32, f32)> = None;
        for r in s.fine.set.finest_records() {
            let d = Vec3::from_slice(&r.direction_height[..3]);
            let Some(d) = d.try_normalize() else { continue };
            if d.dot(toward) < cos
                || !pbd_core::flora::grows_tree(
                    &pbd_app::planet::terrain_config().trees,
                    r.spare[0],
                    r.metadata[1],
                )
                || bot.gave_up.contains(&r.key())
            {
                continue;
            }
            let taken: pbd_core::gather::TreeTaken = s
                .save
                .records
                .get(pbd_core::gather::TREE_KIND, u64::from(r.key()))
                .and_then(|rec| rec.read())
                .unwrap_or_default();
            if s.gather.0.tree_gives(taken.logs, by_axe).is_err() {
                continue;
            }
            let base = d * (planet_radius() + r.direction_height[3]);
            let dist = base.distance(s.feet);
            if best.is_none_or(|b| dist < b.1) {
                best = Some((r.key(), dist));
            }
        }
        let Some((key, _)) = best else {
            return Status::Fail("no tree with wood left within 60 m".into());
        };
        bot.goal = Some(Goal::Tree(key));
        bot.phase = 0;
        bot.phase_s = 0.0;
        return Status::Running;
    };
    let Some(base) = bot.top_of(s, key) else {
        bot.gave_up.insert(key);
        bot.goal = None;
        return Status::Running;
    };
    let taken: pbd_core::gather::TreeTaken = s
        .save
        .records
        .get(pbd_core::gather::TREE_KIND, u64::from(key))
        .and_then(|rec| rec.read())
        .unwrap_or_default();
    if s.gather.0.tree_gives(taken.logs, by_axe).is_err() {
        bot.gave_up.insert(key);
        bot.goal = None;
        bot.count += 1;
        return Status::Running;
    }
    let up = base.normalize();
    match bot.phase {
        0 => {
            // Stand a pace off the trunk, on this side.
            let away = tangent(s.feet - base, up).normalize_or(-s.heading);
            let stand = base + away * 1.7;
            match bot.walk_to(s, out, stand, 0.5) {
                Walked::There => bot.next_phase(),
                Walked::Stuck if bot.act_s > 40.0 => {
                    bot.gave_up.insert(key);
                    bot.goal = None;
                }
                _ => {}
            }
            if bot.phase_s > 30.0 {
                bot.gave_up.insert(key);
                bot.goal = None;
            }
            Status::Running
        }
        _ => {
            let trunk = base + up * 1.3;
            let aimed = bot.aim_at(s, out, trunk);
            if aimed || bot.lmb_down {
                out.lmb = true;
            }
            if bot.phase_s > 9.0 {
                warn!("showcase: no log from tree {key}");
                bot.gave_up.insert(key);
                bot.goal = None;
            }
            Status::Running
        }
    }
}

/// Dig fresh ground ahead, `depth` blocks down each cell, until.
fn dig(bot: &mut Bot, until: &Until, depth: u32, s: &Sight, out: &mut Intent) -> Status {
    if bot.until_met(s, until) {
        return Status::Done;
    }
    let dug = s.tally.dug - bot.mark.dug;
    if dug > bot.count {
        // A block came out: the next one down, or the next cell.
        bot.count = dug;
        bot.tries += 1;
        bot.phase_s = 0.0;
        if let Some(Goal::Cell(key)) = bot.goal
            && let Some(top) = bot.top_of(s, key)
            && !bot.holes.iter().any(|h| h.distance(top) < 1.0)
        {
            bot.holes.push(top);
        }
        if bot.tries >= depth {
            if let Some(Goal::Cell(key)) = bot.goal {
                bot.used.insert(key);
            }
            bot.goal = None;
            bot.tries = 0;
        }
        return Status::Running;
    }
    // A sea cell wanted by name (reef rock, basalt, a mussel bed) is the only
    // block taken: the sand round a reef is left (2026-11-22: the pack filled
    // with it under the water and the reef rock was never reached).
    let only = match until {
        Until::Have(name, _) => match pbd_core::station::item_named(name) {
            Some(pbd_core::inventory::Item::Block(
                m @ (Material::ReefRock | Material::Basalt | Material::MusselBed),
            )) => Some(m),
            _ => None,
        },
        _ => None,
    };
    let Some(Goal::Cell(key)) = bot.goal else {
        bot.tries = 0;
        // Reef rock: the nearest column of it, gone to along the floor, not a
        // roam (2026-11-22: the roam left the reef for dry land 14 m up).
        if only == Some(Material::ReefRock)
            && let Some(d) = nearest_reef_rock(s.up)
        {
            let at = d * (planet_radius() + surface_height(d));
            let off = tangent(at - s.feet, s.up).length();
            if (bot.act_s % 4.0) < s.dt {
                info!(
                    "showcase: dig reef rock: {off:.1} m off, {:.1} s",
                    bot.act_s
                );
            }
            // Within reach, or pinned short of it for 15 s: aimed at from
            // where the bot is (the dig gives it up if the ray cannot meet it).
            if off <= 5.0 || bot.act_s > 15.0 {
                if let Some(key) = s.contact.finest_key(d) {
                    bot.goal = Some(Goal::Cell(key));
                    bot.phase = 0;
                    bot.phase_s = 0.0;
                }
            } else {
                out.held.insert(KeyCode::KeyW);
                bot.steer(s, out, tangent(at - s.feet, s.up), -0.3);
            }
            return Status::Running;
        }
        match bot.cell_ahead(s, 2.2, 4.2) {
            Some((key, _)) => {
                bot.goal = Some(Goal::Cell(key));
                bot.phase = 0;
                bot.phase_s = 0.0;
            }
            None => {
                // Somewhere fresh, round the holes already dug.
                bot.goal = None;
                bot.roam(s, out);
            }
        }
        return Status::Running;
    };
    let Some(top) = bot.top_of(s, key) else {
        bot.used.insert(key);
        bot.goal = None;
        return Status::Running;
    };
    let point = top - s.up * 0.3;
    let aimed = bot.aim_at(s, out, point);
    let on = bot.aimed_cell(s).is_some_and(|(c, _)| c == key);
    // What the aimed block is: soft ground by hand or a shovel, stone by a
    // pickaxe; anything else is left.
    let breakable = bot
        .aimed_cell(s)
        .and_then(|b| digging::material_of(s.fine, s.save, b))
        .filter(|&m| only.is_none_or(|want| m == want))
        .is_some_and(|m| match s.tools.held() {
            // A pickaxe goes down through the soil to the stone under it, as
            // a player digging into the ground does.
            Some(Tool::Pickaxe) => matches!(
                m,
                Material::Stone
                    | Material::Rock
                    | Material::Ore
                    | Material::ReefRock
                    | Material::Basalt
                    | Material::Grass
                    | Material::DryGrass
                    | Material::JungleGrass
                    | Material::Dirt
                    | Material::Soil
                    | Material::Sand
            ),
            _ => matches!(
                m,
                Material::Grass
                    | Material::DryGrass
                    | Material::JungleGrass
                    | Material::Dirt
                    | Material::Soil
                    | Material::Sand
                    | Material::DesertSand
            ),
        });
    if aimed && on && breakable {
        out.lmb = true;
    } else if aimed && on && !bot.lmb_down && bot.phase_s > 0.6 {
        bot.used.insert(key);
        bot.goal = None;
    } else if bot.lmb_down && on {
        out.lmb = true;
    }
    // Aimed and something else in the way (a nearer rise): another cell.
    if aimed && !on && !bot.lmb_down && bot.phase_s > 1.5 {
        bot.used.insert(key);
        bot.goal = None;
    }
    if bot.phase_s > 8.0 {
        bot.used.insert(key);
        bot.goal = None;
    }
    Status::Running
}

/// `Mine`: a stair cut down into the ground with the tool in hand, as a
/// player mines: the cell ahead cleared at head and feet (and one lower
/// while the stair still goes down), then a step into it; level once it is
/// `depth` layers under where it began. A block it cannot break turns the
/// stair a sixth to the right.
fn mine(bot: &mut Bot, until: &Until, depth: u32, s: &Sight, out: &mut Intent) -> Status {
    if bot.until_met(s, until) {
        return Status::Done;
    }
    let Some(c) = s.contact.finest_cell(s.up) else {
        return Status::Running;
    };
    let records = s.fine.set.finest_records();
    let altitude = s.feet.length() - planet_radius();
    let Some(feet_layer) = pbd_core::column::layer_at(altitude + 0.2) else {
        return Status::Running;
    };
    // Hemmed in (trees all round, a ledge it cannot climb): the stair has
    // turned a dozen times with nothing dug, so walk off a few metres and
    // start it again there (2026-11-21: 22 minutes turning in a hollow).
    if bot.mine_turns >= 12 {
        info!(
            "showcase: mine: hemmed in after {} turns; walking off to start again",
            bot.mine_turns
        );
        bot.mine_turns = 0;
        bot.mine_walk_s = 4.0;
        bot.mine_dir = Some(Quat::from_axis_angle(s.up, 2.1) * s.heading);
        bot.away_from = None;
    }
    if bot.mine_walk_s > 0.0 {
        bot.mine_walk_s -= s.dt;
        let away = bot
            .mine_dir
            .map_or(s.heading, |d| tangent(d, s.up).normalize_or(s.heading));
        out.held.insert(KeyCode::KeyW);
        bot.steer(s, out, away, -0.2);
        if bot.mine_walk_s < 2.5 && (bot.mine_walk_s + s.dt) >= 2.5 {
            out.taps.push(KeyCode::Space);
        }
        if bot.mine_walk_s <= 0.0 {
            bot.away_from = None;
            bot.phase_s = 0.0;
        }
        return Status::Running;
    }
    let dir = *bot.mine_dir.get_or_insert(s.heading);
    let dir = tangent(dir, s.up).normalize_or(s.heading);
    // Mining stays near where it began (the forge and the bench are there):
    // past 25 m the stair turns back round toward the start, a winding
    // working rather than a tunnel off across the land.
    let start = *bot.away_from.get_or_insert(s.feet);
    let back = tangent(start - s.feet, s.up);
    let dir = if back.length() > 25.0 && back.normalize().dot(dir) < 0.3 {
        let home = Quat::from_axis_angle(s.up, -0.6) * back.normalize();
        bot.mine_dir = Some(home);
        home
    } else {
        dir
    };
    // The neighbour most along the stair.
    let nb = &s.fine.set.finest_neighbors;
    let centre_of = |i: usize| Vec3::from_slice(&records[i].direction_height[..3]).normalize();
    let here = centre_of(c);
    let Some(&next) = nb[c][..records[c].degree()].iter().max_by(|a, b| {
        let da = tangent(centre_of(**a as usize) - here, s.up)
            .normalize_or_zero()
            .dot(dir);
        let db = tangent(centre_of(**b as usize) - here, s.up)
            .normalize_or_zero()
            .dot(dir);
        da.total_cmp(&db)
    }) else {
        return Status::Running;
    };
    let next = next as usize;
    let key = records[next].key();
    // Down until the feet are `depth` layers under the ground the cell
    // ahead was made with.
    let surface =
        pbd_core::column::layer_at(records[next].direction_height[3]).unwrap_or(feet_layer);
    let down = feet_layer + depth as usize > surface + 1;
    let floor = if down {
        feet_layer.saturating_sub(1)
    } else {
        feet_layer
    };
    // Top first, so nothing is left hanging over the step.
    let solid = |layer: usize| {
        digging::material_of(s.fine, s.save, (key, layer))
            .filter(|m| m != &Material::Air && !m.is_water() && !m.is_lamp())
    };
    let block = (floor..=feet_layer + 1).rev().find(|&l| solid(l).is_some());
    let point_of = |layer: usize| {
        centre_of(next) * (planet_radius() + pbd_core::column::layer_altitude(layer) + 0.5)
    };
    // Ore showing in the walls round the stair is cut first, as a player
    // follows a vein.
    let ore_at =
        |k: u32, l: usize| digging::material_of(s.fine, s.save, (k, l)) == Some(Material::Ore);
    if bot.ore_goal.is_some_and(|(k, l)| !ore_at(k, l)) {
        bot.ore_goal = None;
        bot.phase_s = 0.0;
    }
    if bot.ore_goal.is_none() {
        let mut best: Option<((u32, usize), f32)> = None;
        for i in std::iter::once(c).chain(nb[c][..records[c].degree()].iter().map(|&n| n as usize))
        {
            let k = records[i].key();
            for l in feet_layer.saturating_sub(1)..=feet_layer + 2 {
                // Ore under a standing tree does not dig ("Cut down the
                // tree first"): leave it in the wall.
                if !ore_at(k, l)
                    || bot.ore_gave_up.contains(&(k, l))
                    || digging::under_standing_tree(s.fine, s.save, s.gather.0.axe_logs, (k, l))
                {
                    continue;
                }
                let at =
                    centre_of(i) * (planet_radius() + pbd_core::column::layer_altitude(l) + 0.5);
                let d = at.distance(s.eye);
                if d < 3.2 && best.is_none_or(|b| d < b.1) {
                    best = Some(((k, l), d));
                }
            }
        }
        if let Some((goal, _)) = best {
            bot.ore_goal = Some(goal);
            bot.phase_s = 0.0;
        }
    }
    if let Some((k, l)) = bot.ore_goal {
        if bot.fetch_tool(s, out, Some(Tool::Pickaxe)) {
            return Status::Running;
        }
        let i = records.iter().position(|r| r.key() == k);
        if let Some(i) = i {
            let at = centre_of(i) * (planet_radius() + pbd_core::column::layer_altitude(l) + 0.5);
            let aimed = bot.aim_at(s, out, at);
            let on = bot.aimed_cell(s) == Some((k, l));
            if bot.phase_s > 8.0 {
                // Held on it far past its break time and it is still there:
                // something the game refuses (2026-11-21, a rooted vein held
                // the bot for 100 minutes). Leave it.
                info!("showcase: mine: ore at cell {k} layer {l} will not break; leaving it");
                bot.ore_gave_up.insert((k, l));
                bot.ore_goal = None;
                bot.phase_s = 0.0;
            } else if on && (aimed || bot.lmb_down) {
                out.lmb = true;
            } else if bot.phase_s > 2.5 {
                // Out of the crosshair's reach from here.
                bot.ore_gave_up.insert((k, l));
                bot.ore_goal = None;
            }
            let dug = s.tally.dug - bot.mark.dug;
            if dug > bot.count {
                bot.count = dug;
                bot.phase_s = 0.0;
            }
            return Status::Running;
        }
        bot.ore_goal = None;
    }
    // Ground under a standing tree does not dig ("Cut down the tree
    // first"), and a station is the player's own: the stair turns from
    // either at once.
    if let Some(layer) = block
        && (digging::under_standing_tree(s.fine, s.save, s.gather.0.axe_logs, (key, layer))
            || solid(layer).is_some_and(|m| pbd_core::station::station_of(m).is_some()))
    {
        bot.mine_dir = Some(Quat::from_axis_angle(s.up, -std::f32::consts::FRAC_PI_3) * dir);
        bot.mine_turns += 1;
        bot.tries += 1;
        bot.away_from = Some(s.feet);
        if bot.tries > 6 {
            // Trees all round: walk on until the ground ahead is clear.
            out.held.insert(KeyCode::KeyW);
            bot.steer(s, out, s.heading, -0.2);
        }
        return Status::Running;
    }
    match block {
        Some(layer) => {
            bot.tries = 0;
            // The right tool for this block (owner, 2026-11-19, on a
            // pickaxe in soil: "kinda wrong tool").
            if let Some(m) = solid(layer)
                && bot.fetch_tool(s, out, Bot::tool_for(m))
            {
                return Status::Running;
            }
            let aimed = bot.aim_at(s, out, point_of(layer));
            // Any block of the stair's cell the crosshair is on is one to cut.
            let on = bot.aimed_cell(s).is_some_and(|(k, l)| {
                k == key && l >= floor && l <= feet_layer + 1 && solid(l).is_some()
            });
            if (aimed || bot.lmb_down) && on {
                out.lmb = true;
            } else if bot.lmb_down {
                // Aimed elsewhere mid-break: a nearer block in the way.
                let near = bot
                    .aimed_cell(s)
                    .is_some_and(|(k, l)| k == key || (l > floor && l <= feet_layer + 1));
                out.lmb = near;
            }
            if bot.phase_s > 10.0 {
                // A block the tool cannot break: turn the stair.
                info!(
                    "showcase: mine: cell {key} layer {layer} ({:?}) will not break; feet on layer {feet_layer}                      in cell {}, aimed {:?} ({:?}), aimed there {aimed}; turning",
                    solid(layer),
                    records[c].key(),
                    bot.aimed_cell(s),
                    bot.aimed_cell(s)
                        .and_then(|b| digging::material_of(s.fine, s.save, b)),
                );
                bot.mine_dir =
                    Some(Quat::from_axis_angle(s.up, -std::f32::consts::FRAC_PI_3) * dir);
                bot.mine_turns += 1;
                bot.phase_s = 0.0;
                bot.away_from = Some(s.feet);
            }
        }
        None => {
            // Step in; a hop if it catches, and if it still will not go
            // (a trunk, a ledge), the stair turns a sixth to the right.
            let stand = point_of(floor) - s.up * 0.5;
            out.held.insert(KeyCode::KeyW);
            bot.steer(s, out, tangent(stand - s.feet, s.up), -0.35);
            if bot.phase_s > 1.5 && bot.phase_s - s.dt <= 1.5 {
                out.taps.push(KeyCode::Space);
            }
            if bot.phase_s > 3.5 {
                info!("showcase: mine: cannot step into cell {key}; turning the stair");
                bot.mine_dir =
                    Some(Quat::from_axis_angle(s.up, -std::f32::consts::FRAC_PI_3) * dir);
                bot.mine_turns += 1;
                bot.phase_s = 0.0;
                // Home is here now: the stay-near rule must not turn it
                // straight back into the cell it could not enter.
                bot.away_from = Some(s.feet);
            }
        }
    }
    // Any block out resets the clock.
    let dug = s.tally.dug - bot.mark.dug;
    if dug > bot.count {
        bot.count = dug;
        bot.phase_s = 0.0;
        bot.mine_turns = 0;
    }
    // Each new cell stood in resets it too.
    if !matches!(bot.goal, Some(Goal::Cell(k)) if k == records[c].key()) {
        bot.goal = Some(Goal::Cell(records[c].key()));
        bot.phase_s = 0.0;
    }
    Status::Running
}

/// `Focus`: pick the mission to be on, as a player does: open the mission
/// tree (O), fit it to the screen (F), click the mission's card, shut it.
/// Nothing to do when it is already the one on the HUD.
/// Pick `branch` on the path picker (`survival-mode` 6.5), as a player
/// does: the Missions screen opened with O, the picker up (from the Paths
/// plaque if it did not come up with the screen), the path's card pressed,
/// and the screen shut.
fn path(bot: &mut Bot, branch: &str, s: &Sight, out: &mut Intent) -> Status {
    let chosen = s.missions.progress.path.as_deref() == Some(branch);
    match bot.phase {
        0 => {
            if chosen && s.screen != Screen::Missions {
                return Status::Done;
            }
            if s.screen != Screen::Missions {
                out.taps.push(KeyCode::KeyO);
            }
            bot.next_phase();
        }
        1 if bot.phase_s > 1.2 => {
            if s.path_picker {
                bot.next_phase();
            } else if s.screen == Screen::Missions && (bot.phase_s % 1.5) < s.dt * 1.5 {
                out.click = Some(Click::Paths);
            } else if s.screen != Screen::Missions && (bot.phase_s % 1.5) < s.dt * 1.5 {
                out.taps.push(KeyCode::KeyO);
            }
        }
        2 => {
            // The picker as the player sees it, then the card pressed.
            if bot.phase_s < s.dt * 1.5 {
                bot.want_still = true;
            }
            if bot.phase_s > 3.0 {
                out.click = Some(Click::Path(branch.to_string()));
                bot.next_phase();
            }
        }
        3 if bot.phase_s > 1.5 => {
            if !chosen {
                if bot.tries >= 2 {
                    return Status::Fail(format!("the path {branch} could not be picked"));
                }
                bot.tries += 1;
                bot.phase = 1;
                bot.phase_s = 0.0;
                return Status::Running;
            }
            info!("showcase: path {branch} chosen");
            if s.screen == Screen::Missions {
                out.taps.push(KeyCode::KeyO);
            }
            bot.next_phase();
        }
        4 if bot.phase_s > 0.5 => {
            if s.screen == Screen::Missions {
                if (bot.phase_s % 1.0) < s.dt * 1.5 {
                    out.taps.push(KeyCode::Escape);
                }
            } else {
                return Status::Done;
            }
        }
        _ => {}
    }
    if bot.act_s > 30.0 {
        return Status::Fail(format!("could not pick the path {branch}"));
    }
    Status::Running
}

/// Hunt with the weapon in hand (`survival-mode` 6.4): the nearest wild
/// animal of `species` (roster ids, `|` between them) not yet dressed,
/// walked up to, looked at, and struck with the left button held; a kill is
/// struck again where it lies to dress it, and its drops are picked up by
/// walking over them, until.
fn hunt(bot: &mut Bot, species: &str, until: &Until, s: &Sight, out: &mut Intent) -> Status {
    if bot.until_met(s, until) {
        return Status::Done;
    }
    // The hunt walks to its quarry; it digs only out of a hole. Its strokes
    // at the animal are the weapon's; a dig on the way is the tool's, on its
    // own button (2026-11-30: every stroke the spear's, a planned dig never
    // dug, the plan made again for minutes 107 m off).
    bot.no_dig = true;
    let wanted: Vec<&str> = species.split('|').collect();
    let skip = bot.hunt_skip.clone();
    let target = s
        .yard
        .into_iter()
        .flat_map(|y| y.seen(s.origin))
        .filter(|a| {
            a.wild
                && !a.dressed
                && s.land
                    .get(a.species as usize)
                    .is_some_and(|sp| wanted.contains(&sp.id.as_str()))
                && !skip.iter().any(|p| p.distance(a.pos) < 4.0)
        })
        .min_by(|a, b| a.pos.distance(s.feet).total_cmp(&b.pos.distance(s.feet)));
    if bot.act_s > 600.0 {
        return Status::Fail(format!("no {species} hunted in ten minutes"));
    }
    let Some(animal) = target else {
        // None in sight: head for the nearest herd of the first kind, as
        // the tame does.
        if bot.herd_goal.is_none() {
            for kind in &wanted {
                bot.herd_goal = nearest_herd(s, kind);
                if bot.herd_goal.is_some() {
                    break;
                }
            }
            if bot.herd_goal.is_none() {
                return Status::Fail(format!("no {species} within 1.2 km"));
            }
        }
        if let Some(at) = bot.herd_goal
            && bot.walk_to(s, out, at, 20.0) == Walked::There
        {
            bot.herd_goal = None;
            out.held.insert(KeyCode::KeyW);
        }
        return Status::Running;
    };
    bot.herd_goal = None;
    // The weapon in hand before every approach and stroke: a climb out of a
    // hole puts a block in the slot (2026-11-29: hunting with soil in hand
    // after `Select("stone-spear")`, the climb's block select taking over).
    let is_weapon = |item: Item| pbd_app::held::weapon::weapon_of(item).is_some();
    let held_weapon = s.slots.held().is_some_and(|st| is_weapon(st.item));
    let carried_weapon = (0..CARRIED).any(|k| s.slots.get(k).is_some_and(|st| is_weapon(st.item)));
    let below = hunt_climbs(
        (animal.pos - s.feet).dot(s.up),
        tangent(animal.pos - s.feet, s.up).length(),
    );
    if !held_weapon && carried_weapon && !bot.climbing_out && !below {
        if (bot.act_s % 5.0) < s.dt {
            info!("showcase: hunt: the weapon back in hand");
        }
        if let Status::Running = bot.select(s, out, &is_weapon) {
            return Status::Running;
        }
    }
    // A panel left up with no move under way (a climb's block select let
    // go mid-swap): shut, back to the hunt (2026-11-30: the pack open five
    // minutes 5 m from a hen).
    // (A panel left up past its time is shut before the act runs.)
    let dist = tangent(animal.pos - s.feet, s.up).length();
    // The loop guard: no metre nearer this animal in `HUNT_GIVE_UP_S` and
    // it is out of reach (over a ledge, across water): another is picked,
    // and after `HUNT_MAX_SKIPS` the hunt stalls out with the reason.
    match hunt_progress(bot.hunt_best, animal.pos, dist, s.now) {
        HuntProgress::Closer(best) => bot.hunt_best = Some(best),
        HuntProgress::Holding => {}
        HuntProgress::GiveUp => {
            bot.hunt_skip.push(animal.pos);
            bot.hunt_best = None;
            bot.hunt_climb_s = 0.0;
            warn!(
                "showcase: no nearer the {} at {dist:.1} m in {HUNT_GIVE_UP_S:.0} s; another",
                if animal.dead { "kill" } else { "quarry" }
            );
            if bot.hunt_skip.len() >= HUNT_MAX_SKIPS {
                return Status::Fail(format!(
                    "{HUNT_MAX_SKIPS} animals out of reach ({species}), the last at {dist:.1} m"
                ));
            }
            return Status::Running;
        }
    }
    // In a hole below its quarry (2026-11-30: a ravine 5 m from a hen for
    // minutes, the weapon and the climb's block taking the slot in turn,
    // the walk's way out digging dry grass): build up out of it first.
    let rise = (animal.pos - s.feet).dot(s.up);
    // A quarry on a cliff top (day pass 2026-12-01: a hen 16 m up, 10 m
    // off): another, as a player picks the one on the same ground.
    // Only from level ground: from down a hole every quarry is "up", and
    // the way is out of the hole.
    let alt = s.feet.length() - planet_radius();
    let down = pit_below(feet_wet(s), bot.in_pit(s), surface_height(s.up) - alt);
    if hunt_too_high(rise, dist) && down <= 1.0 {
        warn!("showcase: the quarry is {rise:.1} m up a cliff; another");
        bot.hunt_skip.push(animal.pos);
        bot.hunt_best = None;
        bot.hunt_climb_s = 0.0;
        bot.hunt_climb_from = None;
        // Not one of the loop guard's give-ups: there are others below.
        return Status::Running;
    }
    if hunt_climbs(rise, dist) {
        bot.hunt_climb_s += s.dt;
        if bot.hunt_climb_s > HUNT_CLIMB_MAX_S {
            warn!(
                "showcase: {HUNT_CLIMB_MAX_S:.0} s climbing toward a quarry {rise:.1} m up; another"
            );
            bot.hunt_skip.push(animal.pos);
            bot.hunt_best = None;
            bot.hunt_climb_s = 0.0;
            if bot.hunt_skip.len() >= HUNT_MAX_SKIPS {
                return Status::Fail(format!(
                    "{HUNT_MAX_SKIPS} animals out of reach ({species}), the last {rise:.1} m up"
                ));
            }
            return Status::Running;
        }
        // No height made: the one unstick routine (build, cut a step, dig
        // over the head), never the same climb again (CLAUDE.md "A bot is
        // never stuck").
        let alt = s.feet.length() - planet_radius();
        let (from, since) = *bot.hunt_climb_from.get_or_insert((alt, s.now));
        if alt - from >= UNSTICK_GAIN_M {
            bot.hunt_climb_from = Some((alt, s.now));
        } else if climb_no_rise(s.now - since, alt - from) {
            warn!(
                "UNSTICK held: {:.0} s climbing toward a quarry {rise:.1} m up with no rise; building out",
                s.now - since
            );
            bot.hunt_climb_from = None;
            bot.start_unstick(StuckBy::Held, s, alt);
            return Status::Running;
        }
        if (bot.act_s % 5.0) < s.dt {
            info!("showcase: hunt: {rise:.1} m below the quarry {dist:.1} m off; climbing out");
        }
        if bot.climb_s > 6.0 {
            bot.climb_s -= 6.0;
        }
        bot.climb(s, out);
        return Status::Running;
    }
    bot.climb_s = 0.0;
    bot.hunt_climb_from = None;
    if (bot.act_s % 5.0) < s.dt {
        info!(
            "showcase: hunting at {dist:.1} m (dead {}), {:?} in hand",
            animal.dead,
            s.slots.held().map(|st| st.item)
        );
    }
    let centre = animal.pos + animal.pos.normalize() * if animal.dead { 0.15 } else { 0.3 };
    if dist > 1.8 {
        // Near: look at it and swing as it comes in reach, never a blind
        // stroke at the ground ahead (that dug, 2026-11-29).
        if dist < 3.0 && bot.aim_at(s, out, centre) {
            out.held.insert(KeyCode::KeyW);
            out.strike = true;
            out.lmb = true;
        } else if hunt_chases(dist, animal.dead, bot.stuck_s) {
            // Near a live one on open ground: run straight at it, no plan
            // (2026-11-30: a plan made again each time the hen stepped, the
            // bot never inside 7 m in four minutes). Held, the planner.
            bot.track_headway(s);
            let to = tangent(animal.pos - s.feet, s.up);
            bot.steer(s, out, to, -0.1);
            if bot.stuck_s > 0.6 && (s.now % 0.8) < s.dt * 1.5 {
                out.taps.push(KeyCode::Space);
            }
            out.held.insert(KeyCode::KeyW);
            out.held.insert(KeyCode::ShiftLeft);
        } else {
            bot.walk_to(s, out, animal.pos, 1.6);
            // Far off a live one: sprint to close before it wanders or
            // flees (2026-11-29: nine minutes 9 to 60 m off at a walk).
            if hunt_sprints(dist, animal.dead, s.screen == Screen::Playing) {
                out.held.insert(KeyCode::ShiftLeft);
            }
        }
    } else {
        bot.aim_at(s, out, centre);
        out.strike = true;
        out.lmb = true;
        if bot
            .stilled
            .insert(if animal.dead { "dress" } else { "hunt" })
        {
            bot.want_still = true;
        }
    }
    Status::Running
}

/// A checkpoint after a passed shot (owner, 2026-11-30: "You also
/// shouldn't have to start from scratch every time. Save checkpoints"): a
/// showcase playing a saved world (`--world`) copies it to
/// `<world>-ckpt-<next shot>`, which `--world <that> --showcase-from <next
/// shot>` resumes. A memory-only run has nothing to copy.
fn checkpoint(save: &WorldSave, next_shot: usize) {
    let Some(slot) = save.slot() else { return };
    let from = save.root().join(&slot.id);
    let to = save.root().join(checkpoint_id(&slot.id, next_shot));
    let _ = std::fs::remove_dir_all(&to);
    match copy_dir(&from, &to) {
        Ok(()) => info!(
            "SHOWCASE_CHECKPOINT {} (resume with --showcase-from {next_shot})",
            to.display()
        ),
        Err(e) => warn!("showcase: checkpoint {} failed: {e}", to.display()),
    }
}

/// The checkpoint's directory: the world's own id, without any checkpoint
/// suffix it was resumed from, and the shot it resumes at.
fn checkpoint_id(id: &str, next_shot: usize) -> String {
    let base = id.split("-ckpt-").next().unwrap_or(id);
    format!("{base}-ckpt-{next_shot}")
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Seconds spent walking away from a pit given up on.
const PIT_LEAVE_S: f32 = 8.0;

/// The way out of a pit, pure: the candidates (a cell and how far along
/// the heading it lies) best first, then the next best on each failure, so
/// a give-up never retries the same plan.
fn pit_exit_choice(mut cands: Vec<(usize, f32)>, fails: u32) -> Option<usize> {
    if cands.is_empty() {
        return None;
    }
    cands.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    Some(cands[fails as usize % cands.len()].0)
}

/// How far round from the heading a walk away from a pit turns, by the
/// failures so far: 90, 180, 270 degrees, then round again.
fn pit_leave_turn(fails: u32) -> f32 {
    std::f32::consts::FRAC_PI_2 * (1 + (fails.max(1) - 1) % 3) as f32
}

fn pit_leave_way(heading: Vec3, up: Vec3, fails: u32) -> Vec3 {
    Quat::from_axis_angle(up, pit_leave_turn(fails)) * heading
}

/// The acts that gather `n` of a station's input by hand and tool: stone
/// dug with the shovel, logs chopped with the axe.
fn gather_for(item: Item, n: u16) -> Option<Vec<file::Act>> {
    let n = u32::from(n);
    let named = |name: &str| pbd_core::station::item_named(name) == Some(item);
    if named("stone") || item == Item::Block(Material::Stone) {
        // Off the ground by hand first, as the trunk's first shot gathers
        // it; dug only for what is still short (2026-11-30: five minutes
        // digging soil out of a pit for five stones, loose stones about).
        Some(vec![
            file::Act::Hand("hand".into()),
            file::Act::PickUp(file::Until::Have("stone".into(), n)),
            file::Act::Hand("shovel".into()),
            file::Act::Dig(file::Until::Have("stone".into(), n), 2),
        ])
    } else if named("log") {
        Some(vec![
            file::Act::Hand("axe".into()),
            file::Act::Chop(file::Until::Have("log".into(), n)),
        ])
    } else {
        None
    }
}

/// Plank crafts (four planks from a log) to go from `have` to `need`.
fn planks_crafts(have: u32, need: u32) -> u32 {
    need.saturating_sub(have).div_ceil(4)
}

/// Whether a revive sinks onto its bag: within 2.5 m across and more than
/// 1.5 m down.
fn revive_sinks(across: f32, below: f32) -> bool {
    across < 2.5 && below > 1.5
}

/// How the revive reaches a bag lying below the feet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BagWay {
    /// The planned walk, as on land.
    Walk,
    /// Off the bank into the open water beside it.
    ToWater,
    /// Swimming down and in at it.
    SwimDown,
    /// Up for air.
    Air,
}

/// The way to a bag `below` metres under the feet and `across` off
/// (overnight 4): within 10 m and over 1.5 m down it is reached from the
/// water, not the bank over it; `under_s` past 25 s is a breath first.
fn revive_under(across: f32, below: f32, wet: bool, under_s: f32) -> BagWay {
    if across >= 10.0 || below <= 1.5 {
        return BagWay::Walk;
    }
    if !wet {
        BagWay::ToWater
    } else if under_s > 25.0 {
        BagWay::Air
    } else {
        BagWay::SwimDown
    }
}

/// Whether a walk to a dropped bag has gone this long, seconds, without
/// getting a metre nearer, and goes straight at it instead.
fn bag_walk_held(held_s: f32) -> bool {
    held_s > 45.0
}

/// Whether a panel up this long in an act out in the world is a move let
/// go of mid-step: eight seconds (a pack swap takes about two).
fn stale_panel(up_s: f32) -> bool {
    up_s > 8.0
}

/// Whether a dive still swims out: the sea under it is under three metres.
fn dive_swims_out(ground: f32) -> bool {
    ground > -3.0
}

/// The way round (one of 24) whose water 10 to 40 m on is deepest, other
/// than within 45 degrees of `not`: where a swimmer held at a bank goes.
fn deepest_way(s: &Sight, not: Option<Vec3>) -> Vec3 {
    let east = Vec3::Y.cross(s.up).normalize_or(Vec3::X);
    let north = s.up.cross(east);
    let mut best: Option<(f32, Vec3)> = None;
    for k in 0..24 {
        let a = k as f32 / 24.0 * std::f32::consts::TAU;
        let way = east * a.cos() + north * a.sin();
        if not.is_some_and(|n| n.normalize_or_zero().dot(way) > 45f32.to_radians().cos()) {
            continue;
        }
        let depth: f32 = [10.0, 20.0, 30.0, 40.0]
            .iter()
            .map(|m| surface_height((s.up * planet_radius() + way * *m).normalize()))
            .sum();
        if best.is_none_or(|b| depth < b.0) {
            best = Some((depth, way));
        }
    }
    best.map_or(s.heading, |b| b.1)
}

/// Whether a swimmer here is swimming as the missions count it: the sea
/// floor over a metre down and the feet under the sea's level.
fn swum_here(ground: f32, altitude: f32) -> bool {
    ground < -1.0 && altitude < -0.3
}

/// Whether a dive must first go to the sea: the ground under the feet is
/// not 2 m under the sea, or the feet are dry.
fn dive_needs_sea(ground: f32, wet: bool) -> bool {
    ground > -2.0 || !wet
}

/// Whether the hunt runs straight at a live animal: within 16 m and not
/// held at something (the walk's own stuck clock under two seconds).
/// Whether a pillar of `blocks` stands under the feet: risen that many
/// metres (a layer is one), less a little for the walker's footing.
fn pillar_done(from: f32, altitude: f32, blocks: u32) -> bool {
    altitude - from >= blocks as f32 - 0.3
}

/// Whether the hunt builds up first: its quarry stands more than a step
/// above the feet and near, so the bot is in a hole beside it.
/// Whether a climb out held `held_s` seconds has risen too little: the
/// unstick takes it over.
fn climb_no_rise(held_s: f32, risen: f32) -> bool {
    held_s > UNSTICK_HELD_S && risen < UNSTICK_GAIN_M
}

/// Whether a quarry stands too far up to climb to: over
/// `HUNT_CLIMB_MAX_RISE_M` above the feet and near enough across to be up
/// a cliff over them.
fn hunt_too_high(rise: f32, dist: f32) -> bool {
    rise > HUNT_CLIMB_MAX_RISE_M && dist < 12.0
}

/// The most a hunt climbs to reach its quarry, m.
const HUNT_CLIMB_MAX_RISE_M: f32 = 8.0;

fn hunt_climbs(rise: f32, dist: f32) -> bool {
    rise > 1.4 && dist < 10.0
}

fn hunt_chases(dist: f32, dead: bool, stuck_s: f32) -> bool {
    !dead && dist < 16.0 && stuck_s < 2.0
}

/// Whether the hunt sprints: a live animal more than `HUNT_SPRINT_M` off.
fn hunt_sprints(dist: f32, dead: bool, playing: bool) -> bool {
    playing && !dead && dist > HUNT_SPRINT_M
}

/// Past this, m, the hunt sprints at its quarry.
const HUNT_SPRINT_M: f32 = 6.0;

/// Seconds without a metre nearer before a hunt gives an animal up.
const HUNT_GIVE_UP_S: f32 = 45.0;
/// The most seconds the hunt climbs toward one quarry above it.
const HUNT_CLIMB_MAX_S: f32 = 40.0;
/// The metres nearer that count as getting somewhere (a creep of a metre
/// a minute round a bank is not).
const HUNT_GAIN_M: f32 = 3.0;
/// Animals given up before the hunt stalls out.
const HUNT_MAX_SKIPS: usize = 3;

#[derive(Debug, PartialEq)]
enum HuntProgress {
    /// Nearer (or a new target): where it is, the best distance, and when.
    Closer((Vec3, f32, f32)),
    Holding,
    GiveUp,
}

/// The hunt's loop guard, pure: `HUNT_GAIN_M` nearer the same animal (within 4 m
/// of where it was) resets the clock; `HUNT_GIVE_UP_S` without is a give-up.
fn hunt_progress(best: Option<(Vec3, f32, f32)>, pos: Vec3, dist: f32, now: f32) -> HuntProgress {
    match best {
        Some((at, near, since)) if at.distance(pos) < 4.0 && dist > near - HUNT_GAIN_M => {
            if now - since > HUNT_GIVE_UP_S {
                HuntProgress::GiveUp
            } else {
                HuntProgress::Holding
            }
        }
        _ => HuntProgress::Closer((pos, dist, now)),
    }
}

/// After a death: Enter to wake up, then walk to the newest bag lying in the
/// world until it is picked up (the walker takes it within reach).
/// Past this many metres the walk to a dropped bag goes in legs of it.
const BAG_LEG_M: f32 = 60.0;

fn revive(bot: &mut Bot, s: &Sight, out: &mut Intent) -> Status {
    if s.screen == Screen::Dead {
        if (bot.act_s % 1.0) < s.dt * 1.5 {
            out.taps.push(KeyCode::Enter);
        }
        return Status::Running;
    }
    let newest = pbd_app::survival::bags(s.save)
        .into_iter()
        .max_by_key(|(id, _)| *id);
    let Some((id, bag)) = newest else {
        // Back in the pack under water: up and to the shore before the
        // breath runs out (2026-11-30: a bag fetched off a sea floor 18 m
        // down, and the swimmer drowning again over it).
        let altitude = s.feet.length() - planet_radius();
        if surface_height(s.up) < 0.0 && altitude < -0.3 && bot.act_s < 300.0 {
            out.held.insert(KeyCode::Space);
            if let Some((_, stand)) = shore(s, false) {
                out.held.insert(KeyCode::KeyW);
                bot.steer(s, out, tangent(stand - s.feet, s.up), 0.3);
            }
            return Status::Running;
        }
        info!("showcase: the bag is back in the pack");
        return Status::Done;
    };
    if bot.act_s > 600.0 {
        return Status::Fail(format!("could not reach bag {id}"));
    }
    let at = bag.at.pos.as_vec3();
    // A bag on a sea or lake floor: over it, every key let go so the
    // swimmer sinks to it (no dive key; the walk swims at the surface).
    let below = s.feet.length() - at.length();
    let across = tangent(at - s.feet, s.up).length();
    if revive_sinks(across, below) {
        bot.steer(s, out, tangent(at - s.feet, s.up), -1.2);
        // On in as it sinks (day pass 2026-12-01: stood on a shallow bed
        // 2 m from the bag, its point 1.5 m under the feet, for minutes
        // with every key let go): forward holds no one up.
        if across > 0.6 {
            out.held.insert(KeyCode::KeyW);
        }
        return Status::Running;
    }
    // A bag under a ledge or deep beside a bank (overnight 4, the pack
    // dropped by the long swim's drowning): from the bank, into the open
    // water first; in the water, swim down and in at it, every rise let
    // go, and up for air after 25 s under.
    match revive_under(across, below, feet_wet(s), bot.under_s) {
        BagWay::Walk => {}
        BagWay::ToWater => {
            if let Some((water, _)) = shore(s, false) {
                out.held.insert(KeyCode::KeyW);
                bot.steer(s, out, tangent(water - s.feet, s.up), -0.4);
                return Status::Running;
            }
        }
        BagWay::SwimDown => {
            out.held.insert(KeyCode::KeyW);
            bot.steer(s, out, tangent(at - s.feet, s.up), -1.0);
            return Status::Running;
        }
        BagWay::Air => {
            out.held.insert(KeyCode::Space);
            return Status::Running;
        }
    }
    // No nearer in 45 s (the planned walk held short of a bag on a sea
    // floor): 30 s straight at it, swimming as a player would, then the
    // walk again.
    let best = bot.bag_best.get_or_insert((across, s.now));
    if across < best.0 - 1.0 {
        *best = (across, s.now);
    }
    let held = s.now - best.1;
    if bag_walk_held(held) {
        if held > 75.0 {
            bot.bag_best = Some((across, s.now));
        }
        out.held.insert(KeyCode::KeyW);
        if (bot.act_s % 1.0) < 0.35 {
            out.held.insert(KeyCode::Space);
        }
        bot.steer(s, out, tangent(at - s.feet, s.up), 0.0);
        return Status::Running;
    }
    // Far off (day pass 2026-12-01: woken 235 m from the bag, the one
    // long walk planned at it made 86 m in ten minutes): in legs, as the
    // walk to a waypoint goes.
    if across > BAG_LEG_M {
        let leg = leg_toward(s, at.normalize(), BAG_LEG_M);
        let _ = bot.walk_to(s, out, leg, 2.0);
        return Status::Running;
    }
    if bot.walk_to(s, out, at, 0.8) == Walked::There {
        // On it: a step either way until the walker picks it up.
        out.held.insert(if (bot.act_s % 2.0) < 1.0 {
            KeyCode::KeyW
        } else {
            KeyCode::KeyS
        });
    }
    Status::Running
}

/// One step of moving the hotbar's last stack into the pack.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stash {
    Open,
    Pick,
    Put,
    Close,
    /// The pack never opened: begin again.
    Restart,
}

/// The step due at stage `stage`, `since` seconds after the last, the pack
/// open or not; `None` while it waits.
fn stash_step(stage: u8, since: f32, pack_open: bool) -> Option<Stash> {
    match stage {
        0 => Some(Stash::Open),
        1 if pack_open && since > 0.5 => Some(Stash::Pick),
        1 if since > 3.0 => Some(Stash::Restart),
        2 if since > 0.4 => Some(Stash::Put),
        3 if since > 0.4 => Some(Stash::Close),
        4.. => Some(Stash::Restart),
        _ => None,
    }
}

/// An empty hand: bare hands in the tool slot, then an empty hotbar slot by
/// its number key (the drink, the rain).
fn empty_hand(bot: &mut Bot, s: &Sight, out: &mut Intent) -> Status {
    if s.tools.held().is_some() {
        return hand(bot, "hand", s, out);
    }
    let selected_empty = s.slots.get(s.slots.selected()).is_none();
    if selected_empty && s.screen == Screen::Playing && bot.stash.0 == 0 {
        return Status::Done;
    }
    // A full hotbar with room in the pack: its last stack moved into the
    // pack, as a player clears a slot (Day pass 2: a hotbar of grass, seeds
    // and fish and no junk on it, the junk dropped from the pack over and
    // over while the hotbar stayed full, for two minutes).
    let hot_free = (0..SLOTS).any(|k| s.slots.get(k).is_none());
    let pack_free = (SLOTS..CARRIED).find(|&k| s.slots.get(k).is_none());
    if !hot_free || bot.stash.0 > 0 {
        if let Some(j) = bot.stash.2.filter(|_| bot.stash.0 > 0).or(pack_free) {
            if let Some(step) =
                stash_step(bot.stash.0, s.now - bot.stash.1, s.screen == Screen::Pack)
            {
                match step {
                    Stash::Open => out.taps.push(KeyCode::KeyI),
                    Stash::Pick => {
                        out.click = Some(Click::Cell(SLOTS - 1));
                        out.lmb_tap = true;
                    }
                    Stash::Put => {
                        out.click = Some(Click::Cell(j));
                        out.lmb_tap = true;
                    }
                    Stash::Close => {
                        out.taps.push(KeyCode::Escape);
                        info!("showcase: empty hand: a hotbar stack moved into the pack");
                    }
                    Stash::Restart => {}
                }
                bot.stash = match step {
                    Stash::Close | Stash::Restart => (0, s.now, None),
                    _ => (bot.stash.0 + 1, s.now, Some(j)),
                };
            }
            return Status::Running;
        }
        bot.stash = (0, s.now, None);
    }
    if s.screen != Screen::Playing {
        if (bot.act_s % 0.6) < s.dt * 1.5 {
            out.taps.push(KeyCode::Escape);
        }
        return Status::Running;
    }
    let Some(k) = (0..SLOTS).find(|&k| s.slots.get(k).is_none()) else {
        // A full hotbar: junk stored first, as a player clears a slot
        // (2026-11-29: the drink stalled on a hotbar of blocks).
        if bot.act_s < 120.0 {
            bot.store_now = true;
            if bot.make_room(s, out) {
                return Status::Running;
            }
            // A chest being made for the junk (queued by make_room): the
            // queue runs first (2026-11-30: stalled at 42 s with the chest
            // queued, which then freed the slot on resume).
            if !bot.injected.is_empty() {
                return Status::Running;
            }
            // A junk stack dropped lands in the pack's count next frame
            // (day pass 2026-12-01: failed the frame after the drop, the
            // pack full of the blocks the unstick had dug): look again.
            return Status::Running;
        }
        return Status::Fail("no empty hotbar slot".into());
    };
    if (bot.act_s % 0.5) < s.dt * 1.5 {
        out.taps.push(DIGITS[k]);
    }
    if bot.act_s > 10.0 {
        return Status::Fail("could not empty the hand".into());
    }
    Status::Running
}

fn focus(bot: &mut Bot, id: &str, s: &Sight, out: &mut Intent) -> Status {
    let on = |s: &Sight| {
        s.missions
            .progress
            .focused(s.chain)
            .is_some_and(|m| m.id == id)
    };
    match bot.phase {
        0 => {
            // Already the one shown, or already done: nothing to pick.
            if (on(s) || s.missions.progress.is_done(id)) && s.screen != Screen::Missions {
                return Status::Done;
            }
            if s.screen != Screen::Missions {
                out.taps.push(KeyCode::KeyO);
            }
            bot.next_phase();
        }
        1 if bot.phase_s > 0.8 => {
            out.taps.push(KeyCode::KeyF);
            bot.next_phase();
        }
        2 if bot.phase_s > 0.6 => {
            let Some(k) = s.chain.missions.iter().position(|m| m.id == id) else {
                return Status::Fail(format!("no mission {id}"));
            };
            let Some(&(_, at)) = s.cards.iter().find(|(c, _)| *c == k) else {
                return Status::Fail(format!("no card for {id}"));
            };
            out.pointer = Some(at);
            bot.next_phase();
        }
        3 if bot.phase_s > 0.4 => {
            // The card itself pressed, as every other control is: a pointer
            // the real mouse moves off made the click a pan.
            if let Some(k) = s.chain.missions.iter().position(|m| m.id == id) {
                out.click = Some(Click::Card(k));
            }
            out.lmb_tap = true;
            bot.next_phase();
        }
        4 if bot.phase_s > 1.2 => {
            if !on(s) {
                // Twice missed: on without it. A mission counts whether or
                // not it is the HUD's; the five-minute check flags the HUD.
                if bot.tries >= 1 {
                    warn!("showcase: clicking {id} did not make it the mission; going on");
                    // The tree shut first: no walking with a menu up.
                    if s.screen == Screen::Missions {
                        out.taps.push(KeyCode::KeyO);
                    }
                    return Status::Done;
                }
                bot.tries += 1;
                bot.phase = 0;
                bot.phase_s = 0.0;
                return Status::Running;
            }
            if bot.stilled.insert("focus") {
                bot.want_still = true;
            }
            out.taps.push(KeyCode::KeyO);
            bot.next_phase();
        }
        5 if bot.phase_s > 0.4 && s.screen != Screen::Missions => return Status::Done,
        _ => {}
    }
    if bot.act_s > 15.0 {
        return Status::Fail(format!("could not pick {id} on the tree"));
    }
    Status::Running
}

/// The pack's Craft panel: open the pack, click the recipe's row in the
/// list, press CRAFT once per make and wait for the hands to finish, shut it.
/// Whether a recipe input takes a carried item: the same item, or any fish
/// for the cook's "fish" (`cooking::ANY_FISH`).
fn input_takes(input: Item, carried: Item) -> bool {
    input == carried || (input == pbd_core::cooking::ANY_FISH && matches!(carried, Item::Fish(_)))
}

/// What a recipe of `station` lacks from what is carried: the first input
/// short, and how many it needs. `None` when it can be made.
fn short_of(s: &Sight, station: &str, code: &str) -> Option<(Item, u16)> {
    let recipe = s.recipes.0.at(station).find(|r| r.code == code)?;
    recipe.inputs.iter().copied().find(|&(item, n)| {
        (0..CARRIED)
            .filter_map(|i| s.slots.get(i))
            .filter(|st| input_takes(item, st.item))
            .map(|st| u32::from(st.count))
            .sum::<u32>()
            < u32::from(n)
    })
}

fn craft(bot: &mut Bot, code: &str, times: u32, s: &Sight, out: &mut Intent) -> Status {
    let Some(k) = s.recipes.0.at("hand").position(|r| r.code == code) else {
        return Status::Fail(format!("no hand recipe {code}"));
    };
    let busy = !super::craft::state_of(
        s.save,
        pbd_core::station::HAND_RECORD_ID,
        pbd_core::station::hand(),
    )
    .jobs
    .is_empty();
    match bot.phase {
        0 => {
            if s.screen != Screen::Pack {
                out.taps.push(KeyCode::KeyI);
            }
            bot.next_phase();
        }
        1 if bot.phase_s > 0.7 => {
            out.click = Some(Click::Recipe(k));
            bot.next_phase();
        }
        2 if bot.phase_s > 0.5 => bot.next_phase(),
        3 if bot.phase_s > 0.5 => {
            if bot.count >= times {
                bot.phase = 5;
                bot.phase_s = 0.0;
            } else if let Some((item, n)) = short_of(s, "hand", code) {
                // A click with an input short makes nothing: not counted.
                return Status::Fail(format!("{code} needs {n} {item:?}"));
            } else if !busy {
                out.click = Some(Click::CraftHand);
                bot.count += 1;
                if bot.stilled.insert("pack") {
                    bot.want_still = true;
                }
                bot.next_phase();
            }
        }
        4 if bot.phase_s > 0.4 && !busy => {
            bot.phase = 3;
            bot.phase_s = 0.0;
        }
        5 if bot.phase_s > 0.6 => {
            if s.screen == Screen::Pack {
                out.taps.push(KeyCode::KeyI);
            }
            bot.next_phase();
        }
        6 if bot.phase_s > 0.4 => return Status::Done,
        _ => {}
    }
    if bot.act_s > 20.0 + times as f32 * 8.0 {
        return Status::Fail(format!("{code} never finished"));
    }
    Status::Running
}

/// Set the named block down on fresh ground ahead.
fn place(bot: &mut Bot, name: &str, s: &Sight, out: &mut Intent) -> Status {
    // In the world, the pack shut (validation pass 3: the fire's Place ran
    // with the pack still open from its craft, and nothing was set down).
    // Only once selected: the select works through the pack.
    if bot.phase > 0 && s.screen != Screen::Playing {
        if (bot.act_s % 0.6) < s.dt * 1.5 {
            out.taps.push(KeyCode::Escape);
        }
        return Status::Running;
    }
    // A station already standing, and none carried: nothing to place
    // (a shot that sets it down again only if it was taken up). One far off
    // counts too: the station act after walks to it (2026-11-21: the iron
    // age, started on its own, stopped at "block:forge: not carried" with
    // the forge standing where the bronze was smelted).
    if bot.phase == 0
        && carried(s.slots, name) == 0
        && let Some(Item::Block(m)) = pbd_core::station::item_named(name)
        && pbd_core::station::station_of(m).is_some()
        && let Some((_, _, at)) = bot.stations(s, m)
    {
        // Far off (seen: 66 m off and 19 m down, the walk there looping on
        // its first step): a new one made at the bench and set down here,
        // as a player would rather than walk back.
        if at.distance(s.feet) >= STATION_NEAR_M && bot.injected.is_empty() {
            info!(
                "showcase: no {name} carried, the standing one {:.0} m off; making one here",
                at.distance(s.feet)
            );
            if let Some(made) = name.strip_prefix("block:") {
                bot.injected.push_back(file::Act::Bench(made.into(), 1));
                bot.injected.push_back(file::Act::Wait(7.0));
                bot.injected.push_back(file::Act::Place(name.into()));
                return Status::Running;
            }
        }
        return Status::Done;
    }
    if bot.phase == 0 {
        // A tool in hand uses the right button (the shovel tills): put it
        // away first, as a player does (2026-11-23: the campfire never set
        // down, the shovel tilling the grass instead).
        if s.tools.held().is_some() && bot.injected.is_empty() {
            info!("showcase: {name}: the tool put away to place it");
            bot.injected.push_front(file::Act::Hand("hand".into()));
            return Status::Running;
        }
        // How many were carried, one over (0 is unset): placed means one
        // fewer of this block, not any block placed (an up-and-out on the
        // way set dry grass, and the forge was taken as placed).
        if bot.count == 0 {
            bot.count = carried(s.slots, name) + 1;
        }
        let name = name.to_string();
        match bot.select(s, out, &|item| wanted(&name, item)) {
            Status::Done => bot.next_phase(),
            Status::Fail(why) => return Status::Fail(format!("{name}: {why}")),
            Status::Running => {}
        }
        return Status::Running;
    }
    if s.tally.placed > bot.mark.placed
        && (bot.count == 0 || carried(s.slots, name) + 1 < bot.count)
    {
        return Status::Done;
    }
    if bot.act_s > 90.0 {
        return Status::Fail(format!("{name} was never placed"));
    }
    let Some(Goal::Cell(key)) = bot.goal else {
        // Level ground or a step down: a block set on a rise is set
        // against its wall, beside the player.
        let mine = s
            .contact
            .finest_cell(s.up)
            .and_then(|i| s.fine.set.finest_records().get(i))
            .map(|r| r.key());
        // 2.2 to 6 m: by a field, a pen and the bot's own pits the 2.6 to
        // 4.2 m ring held no fresh level cell (2026-11-23, the forge never
        // set down after 90 s of roaming).
        let best = bot
            .fresh_cells(s, 2.2, 6.0)
            .into_iter()
            .filter(|(k, top, _)| (*top - s.feet).dot(s.up) < 1.2 && Some(*k) != mine)
            .map(|(k, top, _)| {
                let a = signed_angle(s.heading, tangent(top - s.feet, s.up), s.up).abs();
                (k, a)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((key, _)) => {
                bot.goal = Some(Goal::Cell(key));
                bot.phase_s = 0.0;
                bot.tries = 0;
            }
            None => bot.roam(s, out),
        }
        return Status::Running;
    };
    let Some(top) = bot.top_of(s, key) else {
        bot.goal = None;
        return Status::Running;
    };
    let aimed = bot.aim_at(s, out, top - s.up * 0.2);
    let mine = s
        .contact
        .finest_cell(s.up)
        .and_then(|i| s.fine.set.finest_records().get(i))
        .map(|r| r.key());
    let on = bot.aimed_cell(s).is_some_and(|(c, _)| c == key)
        && s.aim
            .is_some_and(|t| t.place.is_some_and(|p| Some(p.cell) != mine));
    // A walk on may have taken a tool back up (the shovel to dig through):
    // away again before the right button, or it tills.
    if s.tools.held().is_some() {
        bot.fetch_tool(s, out, None);
        return Status::Running;
    }
    // Climbing out on the way sets blocks from another slot and can empty
    // it (2026-11-23: "the selected slot holds no block", the forge carried
    // the whole time): the item selected again first.
    if !s.slots.held().is_some_and(|st| wanted(name, st.item)) {
        info!("showcase: {name}: no longer selected; selecting it again");
        bot.phase = 0;
        bot.goal = None;
        return Status::Running;
    }
    if aimed && on && bot.phase_s > 0.3 && bot.tries < 3 {
        out.rmb_tap = true;
        bot.tries += 1;
        bot.phase_s = 0.0;
    }
    if bot.phase_s > 3.0 {
        bot.used.insert(key);
        bot.goal = None;
        bot.tries = 0;
    }
    // A pit by the bench (2026-11-23: the forge's shot, walled round in the
    // bot's own digging) takes longer to find a cell in: a step up is fine
    // (the filter above), and a minute and a half.
    if bot.act_s > 90.0 {
        return Status::Fail(format!("{name} was never placed"));
    }
    Status::Running
}

/// A station's panel: walk to the nearest placed one, F, press the recipe
/// once per make and wait for it, F to shut.
/// How a missed station aim tries again (`station`): the first misses
/// aim at another point, then the bot backs off, then it climbs out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StationRetry {
    AimAgain,
    BackOff,
    ClimbOut,
}

/// How far round a placed station the bot never digs, metres: about two
/// cells (a tile is 2.8 m across).
const STATION_SPARE_M: f32 = 5.0;

/// Whether a dig hit at `hit` is spared for the station whose floor (the
/// bottom of its cell) is at `at`: within [`STATION_SPARE_M`] across the
/// ground and no higher than a cell over its floor (a block over the head
/// in a hole may still be dug out of the way).
fn station_spares(at: Vec3, hit: Vec3, up: Vec3) -> bool {
    let rise = (hit - at).dot(up);
    tangent(hit - at, up).length() < STATION_SPARE_M && rise < 1.0
}

fn station_retry(misses: u32) -> StationRetry {
    match misses % 4 {
        1 => StationRetry::AimAgain,
        2 => StationRetry::BackOff,
        3 => StationRetry::ClimbOut,
        _ => StationRetry::AimAgain,
    }
}

/// How far below a lamp station's middle the aim goes, by misses: the
/// ground's top face first, then the fire itself, then lower into the
/// block, then just under the top edge, so a ray clipping a pit's rim
/// finds another way in.
fn station_aim_drop(misses: u32) -> f32 {
    [0.6, -0.1, 0.9, 0.52][(misses % 4) as usize]
}

/// The player's waypoint standing on a campfire at `at`, if one does.
fn fire_mark(s: &Sight, at: Vec3) -> Option<pbd_core::map::Mark> {
    super::map_screen::marks_of(s.save)
        .into_iter()
        .rev()
        .find(|m| m.direction().distance(at.normalize()) * planet_radius() < FIRE_MARK_M)
}

/// How near a waypoint stands to a campfire to be its waypoint, metres.
const FIRE_MARK_M: f32 = 4.0;

/// How the bot gets to its campfire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FireWay {
    /// At it with no waypoint on it: put one there.
    Mark,
    /// Far from it with a waypoint on it: follow the waypoint back.
    Follow,
    /// The usual walk (near, or no waypoint to follow).
    Walk,
}

/// The way to the campfire `off` metres away, pure: a waypoint is put on
/// it once from the map wherever the bot is (`tried` stops a failed mark
/// repeating; day pass 2026-12-01: a fire placed before waypoints were
/// set, 118 m off, was rebuilt instead of gone back to), and a marked fire
/// past `STATION_NEAR_M` is gone back to by its waypoint.
/// How a waypoint walk back to the fire stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FollowProgress {
    Nearer,
    Holding,
    GiveUp,
}

/// Seconds a walk back to the fire may get no nearer before a fire is made
/// where the bot is.
const FOLLOW_GIVE_UP_S: f32 = 30.0;

/// The walk back, pure: `best` the nearest it has been, `off` now, `held_s`
/// since it was last nearer by 3 m.
fn follow_progress(best: f32, off: f32, held_s: f32) -> FollowProgress {
    if off < best - 3.0 {
        FollowProgress::Nearer
    } else if held_s > FOLLOW_GIVE_UP_S {
        FollowProgress::GiveUp
    } else {
        FollowProgress::Holding
    }
}

fn fire_way(off: f32, marked: bool, tried: bool) -> FireWay {
    if !marked && !tried {
        FireWay::Mark
    } else if marked && off > STATION_NEAR_M {
        FireWay::Follow
    } else {
        FireWay::Walk
    }
}

fn station(
    bot: &mut Bot,
    material: Material,
    code: &str,
    times: u32,
    s: &Sight,
    out: &mut Intent,
) -> Status {
    let found = bot.stations(s, material);
    // The nearest workbench or campfire far off (across water, past a
    // hill): a new one here, as a player makes one rather than walk back
    // (seen 2026-11-20: a bench 92 m off through the sea, a fire 57 m).
    let (made, block) = match material {
        Material::Workbench => ("workbench", "block:workbench"),
        Material::Campfire => ("campfire", "block:campfire"),
        // A forge is made at the bench: only placed here when carried.
        Material::Forge if carried(s.slots, "block:forge") > 0 => ("forge", "block:forge"),
        _ => ("", ""),
    };
    // Only when it can be made (or is carried): else the walk to the far one.
    let affordable = carried(s.slots, block) > 0
        || (short_of(s, "hand", made).is_none()
            && (material != Material::Workbench || carried(s.slots, "planks") >= 6));
    // None placed at all: one made here when it can be (2026-11-22: the
    // raft's bench step stalled, "no Workbench placed").
    let Some((cell, layer, at)) = found else {
        // Planks from logs count: a log makes four.
        let can = affordable
            || (material == Material::Workbench
                && carried(s.slots, "planks") + 4 * carried(s.slots, "log") >= 6);
        if bot.phase == 0 && !made.is_empty() && bot.injected.is_empty() && can {
            info!("showcase: no {made} placed; making one here");
            if carried(s.slots, block) == 0 {
                if material == Material::Workbench && carried(s.slots, "planks") < 6 {
                    bot.injected.push_back(file::Act::Craft("planks".into(), 2));
                }
                bot.injected.push_back(file::Act::Craft(made.into(), 1));
                bot.injected.push_back(file::Act::Wait(5.0));
            }
            bot.injected.push_back(file::Act::Place(block.into()));
            return Status::Running;
        }
        if !bot.injected.is_empty() {
            return Status::Running;
        }
        return Status::Fail(format!("no {material:?} placed"));
    };
    // The campfire is found by its waypoint (owner, 2026-12-01: "Use
    // waypoints to get back to campfire, that's what they're for"): one is
    // put on it the first time the bot is at it, and from far off (a hunt
    // 230 m away) the bot follows that waypoint back instead of making a
    // new fire.
    if material == Material::Campfire && bot.phase == 0 && bot.injected.is_empty() {
        let marked = fire_mark(s, at);
        let off = tangent(at - s.feet, s.up).length();
        // A follow that gets no nearer (day pass 2026-12-01, the owner
        // watching: "why is bot spining back and forth": the walk's first
        // step 1-2 m off replanned every 2 s, the fire 99 m off for
        // minutes): given up for a fire made here.
        let way = fire_way(off, marked.is_some(), bot.fire_mark_tried == Some(cell));
        let way = if way == FireWay::Follow {
            let (best, since) = *bot.fire_follow.get_or_insert((off, s.now));
            match follow_progress(best, off, s.now - since) {
                FollowProgress::Nearer => {
                    bot.fire_follow = Some((off, s.now));
                    way
                }
                FollowProgress::Holding => way,
                FollowProgress::GiveUp => {
                    warn!(
                        "showcase: no nearer the campfire in {FOLLOW_GIVE_UP_S:.0} s ({off:.0} m off); a fire here"
                    );
                    bot.fire_mark_tried = Some(cell);
                    bot.fire_follow_gave_up = Some(cell);
                    FireWay::Walk
                }
            }
        } else if bot.fire_follow_gave_up == Some(cell) && off > STATION_NEAR_M {
            FireWay::Walk
        } else {
            way
        };
        let way = if bot.fire_follow_gave_up == Some(cell) && way == FireWay::Follow {
            FireWay::Walk
        } else {
            way
        };
        match way {
            FireWay::Mark => {
                info!("showcase: the campfire {off:.0} m off; a waypoint on it from the map");
                bot.fire_mark_tried = Some(cell);
                bot.injected.push_back(file::Act::MarkFire);
                return Status::Running;
            }
            FireWay::Follow => {
                // The pack left open by a climb's select (day pass
                // 2026-12-01: a minute "following" W1 at 101 m with the pack
                // up and the walk's keys going nowhere): shut it first.
                if s.screen == Screen::Pack {
                    if (bot.act_s % 0.5) < s.dt * 1.5 {
                        out.taps.push(KeyCode::KeyI);
                    }
                    return Status::Running;
                }
                if let Some(m) = marked {
                    if (bot.act_s % 10.0) < s.dt {
                        info!(
                            "showcase: following waypoint W{} back to the campfire, {off:.0} m off",
                            m.number
                        );
                    }
                    let _ = to_mark(bot, m, s, out);
                    // The 45 s "not reached" clock runs from the waypoint's
                    // end, not across the walk back.
                    bot.phase_s = 0.0;
                    return Status::Running;
                }
            }
            FireWay::Walk => {}
        }
    }
    if bot.phase == 0
        && !made.is_empty()
        && at.distance(s.feet) > STATION_NEAR_M
        && bot.injected.is_empty()
        && affordable
    {
        info!(
            "showcase: the {made} is {:.0} m off; making one here",
            at.distance(s.feet)
        );
        if carried(s.slots, block) == 0 {
            if material == Material::Workbench && carried(s.slots, "planks") < 6 {
                bot.injected.push_back(file::Act::Craft("planks".into(), 2));
            }
            bot.injected.push_back(file::Act::Craft(made.into(), 1));
            // The craft is queued, not done: its seconds pass before the
            // block is in the pack to place (seen 2026-11-20: placed at
            // once, "not carried", and a second campfire queued).
            bot.injected.push_back(file::Act::Wait(5.0));
        }
        bot.injected.push_back(file::Act::Place(block.into()));
        return Status::Running;
    }
    // Far off and short of what a new one takes: gathered here, once, then
    // made here (2026-11-30: the campfire 89 m off over a ridge, the walk
    // held for minutes, one stone short of a new one).
    if bot.phase == 0
        && !made.is_empty()
        && at.distance(s.feet) > 2.0 * STATION_NEAR_M
        && bot.injected.is_empty()
        && !affordable
        && bot.tries == 0
        && let Some((item, n)) = short_of(s, "hand", made)
        && let Some(acts) = gather_for(item, n)
    {
        info!(
            "showcase: the {made} is {:.0} m off and a new one is short of {item:?}; gathering it",
            at.distance(s.feet)
        );
        bot.tries = 1;
        bot.injected.extend(acts);
        return Status::Running;
    }
    let row = pbd_core::station::station_of(material).expect("a station");
    let busy = !super::craft::state_of(
        s.save,
        super::craft::station_id(Some((cell, layer as u16))),
        row,
    )
    .jobs
    .is_empty();
    let open = if material == Material::Campfire {
        Screen::Kitchen
    } else {
        Screen::Forge
    };
    let k = if code == REPAIR {
        Some(0)
    } else {
        s.recipes.0.at(row.code).position(|r| r.code == code)
    };
    let Some(k) = k else {
        return Status::Fail(format!("the {} makes no {code}", row.name()));
    };
    match bot.phase {
        0 => {
            // A station up a wall too high to step (the bot is in a hole
            // beside it): build up to it.
            let rise = (at - s.feet).dot(s.up);
            if (bot.phase_s % 5.0) < s.dt {
                info!(
                    "showcase: walking to the {}: {:.1} m off, {:.1} m up",
                    row.name(),
                    tangent(at - s.feet, s.up).length(),
                    rise
                );
            }
            // Not there in 45 s without digging near it: a fresh one on
            // open ground here, as a player would (survival bot run 8).
            if bot.phase_s > 45.0 && !made.is_empty() && bot.injected.is_empty() && affordable {
                info!("showcase: the {made} not reached in 45 s; making one here on open ground");
                if carried(s.slots, block) == 0 {
                    if material == Material::Workbench && carried(s.slots, "planks") < 6 {
                        bot.injected.push_back(file::Act::Craft("planks".into(), 2));
                    }
                    bot.injected.push_back(file::Act::Craft(made.into(), 1));
                    bot.injected.push_back(file::Act::Wait(5.0));
                }
                bot.injected.push_back(file::Act::Place(block.into()));
                bot.phase_s = 0.0;
                return Status::Running;
            }
            // A walk goes nowhere with a panel open (Day pass 2: the pack
            // left open by the junk clearing, "walking to the campfire: 3.4
            // m off" for a minute): shut it first, as a player would.
            if s.screen != Screen::Playing {
                if (bot.phase_s % 0.6) < s.dt * 1.5 {
                    out.taps.push(KeyCode::Escape);
                }
                return Status::Running;
            }
            if rise > 0.9 && tangent(at - s.feet, s.up).length() < 3.5 {
                bot.climb(s, out);
            } else if bot.walk_to(s, out, at, 2.0) == Walked::There {
                info!(
                    "showcase: at the {} in cell {cell} layer {layer}, {:.1} m from the eye, {:.1} m over the feet",
                    row.name(),
                    at.distance(s.eye),
                    (at - s.feet).dot(s.up)
                );
                bot.next_phase();
            }
        }
        1 => {
            // Its top half: from below, the middle sits on the block under it.
            // A campfire is a light the eye ray passes: F goes on the
            // ground it stands on.
            let (point, want) = if material.is_lamp() {
                (
                    at - s.up * station_aim_drop(bot.station_misses),
                    (cell, layer - 1),
                )
            } else {
                (at + s.up * 0.3, (cell, layer))
            };
            bot.aim_at(s, out, point);
            // A lamp's own cell too: aimed at the fire itself, the ray may
            // stop on it (2026-11-30: from a hole beside the fire the ray
            // found nothing on its ground for minutes).
            let aimed = bot.aimed_cell(s);
            let on = aimed == Some(want) || (material.is_lamp() && aimed == Some((cell, layer)));
            if on && bot.phase_s > 0.3 {
                out.taps.push(KeyCode::KeyF);
                bot.station_misses = 0;
                bot.next_phase();
            } else if bot.phase_s > 3.0 {
                // Missed (2026-11-30: in a pit beside the campfire the ray
                // stayed on the pit's soil, and the walk back in and the
                // same aim looped for minutes): the next way in each time.
                bot.station_misses += 1;
                let way = station_retry(bot.station_misses);
                info!(
                    "showcase: the {} aim missed ({:?} wanted, {:?} aimed); {way:?}",
                    row.name(),
                    want,
                    bot.aimed_cell(s)
                );
                bot.phase = match way {
                    StationRetry::AimAgain => 1,
                    StationRetry::BackOff => 7,
                    StationRetry::ClimbOut => 8,
                };
                bot.phase_s = 0.0;
                bot.walk_anchor = None;
                bot.climb_s = 0.0;
            }
        }
        // Back off to 3.5 m from the station, then aim again from there.
        7 => {
            let away = tangent(s.feet - at, s.up).normalize_or(s.heading);
            let off = tangent(s.feet - at, s.up).length();
            if off > 3.5 || bot.phase_s > 4.0 {
                bot.phase = 1;
                bot.phase_s = 0.0;
            } else {
                let goal = s.feet + away * 2.0;
                let _ = bot.walk_to(s, out, goal, 0.2);
            }
        }
        // Climb out of the hole until the feet are level with the
        // station's ground, then walk in again.
        8 => {
            let rise = (at - s.feet).dot(s.up);
            if rise < 0.6 || bot.phase_s > 30.0 {
                bot.phase = 0;
                bot.phase_s = 0.0;
                bot.walk_anchor = None;
            } else {
                bot.climb(s, out);
            }
        }
        2 => {
            if s.screen == open && bot.phase_s > 0.6 {
                bot.next_phase();
            } else if bot.phase_s > 2.0 {
                bot.phase = 1;
                bot.phase_s = 0.0;
            }
        }
        3 => {
            if bot.count >= times {
                if !busy && bot.phase_s > 0.6 {
                    bot.phase = 5;
                    bot.phase_s = 0.0;
                }
            } else if !busy && bot.phase_s > 0.5 {
                // A job the station cannot start is not one made: say what
                // is short (a gate's rope, seen 2026-11-20).
                if let Some(recipe) = s.recipes.0.at(row.code).find(|r| r.code == code) {
                    let held = |item: Item| -> u32 {
                        (0..CARRIED)
                            .filter_map(|i| s.slots.get(i))
                            .filter(|st| input_takes(item, st.item))
                            .map(|st| u32::from(st.count))
                            .sum()
                    };
                    if let Some((item, n)) = recipe
                        .inputs
                        .iter()
                        .find(|(item, n)| held(*item) < u32::from(*n))
                    {
                        return Status::Fail(format!("{code} needs {n} {item:?}"));
                    }
                }
                out.click = Some(match material {
                    _ if code == REPAIR => Click::Repair,
                    Material::Campfire => Click::Cook(code.to_string()),
                    Material::Forge => Click::Smelt(code.to_string()),
                    _ => Click::Well(k),
                });
                bot.next_phase();
            }
        }
        4 if bot.phase_s > 0.5 => {
            if material == Material::Workbench && code != REPAIR {
                out.click = Some(Click::CraftBench);
            }
            if bot.stilled.insert(if material == Material::Campfire {
                "cook"
            } else {
                "bench"
            }) {
                bot.want_still = true;
            }
            bot.count += 1;
            bot.phase = 3;
            bot.phase_s = 0.0;
        }
        5 => {
            if s.screen == open {
                out.taps.push(KeyCode::KeyF);
            }
            bot.next_phase();
        }
        6 if bot.phase_s > 0.4 => {
            if s.screen == Screen::Playing {
                return Status::Done;
            }
            bot.phase = 5;
        }
        _ => {}
    }
    // The walk there counts too, and a station may be a long walk back.
    if bot.act_s > 600.0 + times as f32 * 40.0 {
        return Status::Fail(format!("{code} at the {} never finished", row.name()));
    }
    Status::Running
}

/// The `Repair` act's stand-in for a recipe code at the workbench.
const REPAIR: &str = "repair";

/// The `UseAt` act: walk to the nearest placed block named `name`
/// (`still`), aim at it and press F once with what is in hand.
/// The `Level` act: the yard's cells off the shore's band filled (`raise`)
/// or dug (`lower`), the nearest first, each through the player's buttons.
fn level(bot: &mut Bot, raise: bool, s: &Sight, out: &mut Intent) -> Status {
    let Some((_, _, sea, cells)) = super::construction::YARD_LEVEL
        .lock()
        .ok()
        .and_then(|l| l.clone())
    else {
        return Status::Fail("no yard to level (PBD_YARD_FIND)".into());
    };
    if s.screen != Screen::Playing {
        if (bot.act_s % 0.6) < s.dt * 1.5 {
            out.taps.push(KeyCode::Escape);
        }
        return Status::Running;
    }
    let solid = |c: u32, l: usize| {
        digging::material_of(s.fine, s.save, (c, l))
            .is_some_and(|m| m != Material::Air && !m.is_water())
    };
    // The first open layer over the ground, read from the sea's band down.
    let top = |c: u32| -> usize {
        let hi = usize::from(sea) + 8;
        (usize::from(sea).saturating_sub(8)..=hi)
            .rev()
            .find(|&l| solid(c, l))
            .map_or(usize::from(sea).saturating_sub(8), |l| l + 1)
    };
    let wants = |c: u32| {
        let t = top(c);
        if raise {
            t < usize::from(sea)
        } else {
            t > usize::from(sea) + 2
        }
    };
    let next = cells
        .iter()
        .copied()
        .filter(|c| !bot.level_skip.contains(c) && wants(*c))
        .filter_map(|c| {
            let d = pbd_core::cell_key::key_direction(c)?;
            Some((c, d))
        })
        .min_by(|a, b| {
            let da = (a.1 * planet_radius()).distance(s.feet);
            let db = (b.1 * planet_radius()).distance(s.feet);
            da.total_cmp(&db)
        });
    let Some((cell, d)) = next else {
        info!(
            "showcase: level ({}) done",
            if raise { "raise" } else { "lower" }
        );
        bot.level_skip.clear();
        return Status::Done;
    };
    if bot.level_cell != Some(cell) {
        bot.level_cell = Some(cell);
        bot.phase = 0;
        bot.phase_s = 0.0;
    }
    let t = top(cell);
    let point = if raise {
        d * (planet_radius() + pbd_core::column::layer_altitude(t) - 0.05)
    } else {
        d * (planet_radius() + pbd_core::column::layer_altitude(t - 1) + 0.5)
    };
    if bot.phase_s > 25.0 {
        warn!("showcase: level: cell {cell} left as it is");
        bot.level_skip.push(cell);
        bot.level_cell = None;
        return Status::Running;
    }
    if raise {
        // The block in hand and no tool, as the climb has it.
        let dirt = (0..SLOTS).find(|&k| s.slots.get(k).is_some_and(|st| junk_block(st.item)));
        if dirt.is_some() && bot.fetch_tool(s, out, None) {
            return Status::Running;
        }
        if let Some(k) = dirt
            && s.slots.selected() != k
        {
            out.taps.push(DIGITS[k]);
            return Status::Running;
        }
    }
    let off = tangent(point - s.feet, s.up).length();
    if off > 2.8 {
        let _ = bot.walk_to(s, out, point, 2.2);
        return Status::Running;
    }
    bot.aim_at(s, out, point);
    if raise {
        if (bot.phase_s % 0.6) < s.dt * 1.5 && !bot.rmb_down {
            out.rmb_tap = true;
        }
    } else {
        out.lmb = true;
    }
    Status::Running
}

/// A walk-out stair's cells in a basin: the dig cells within 1.5 m of the
/// basin's long axis, by their rank from its `end` (0 at the end), each a
/// cell's spacing on. The cell of rank `r` keeps the layers at or under
/// `top - r` until the rest is dug.
fn stair_rank(at: Vec3, end: Vec3, axis: Vec3, up: Vec3) -> Option<u16> {
    let off = tangent(at - end, up);
    let along = off.dot(axis);
    let side = (off - axis * along).length();
    (side < 1.5 && along > -1.0).then(|| (along / 2.833).round().max(0.0) as u16)
}

/// Whether the tree on `cell` still stands: its cell grows one and the axe
/// has not had all its logs (the rule the pick obeys).
fn tree_stands(bot: &mut Bot, s: &Sight, cell: u32) -> bool {
    let Some(r) = bot.record(s, cell) else {
        return false;
    };
    if !pbd_core::flora::grows_tree(
        &pbd_app::planet::terrain_config().trees,
        r.spare[0],
        r.metadata[1],
    ) {
        return false;
    }
    let taken: pbd_core::gather::TreeTaken = s
        .save
        .records
        .get(pbd_core::gather::TREE_KIND, u64::from(cell))
        .and_then(|rec| rec.read())
        .unwrap_or_default();
    taken.logs < s.gather.0.axe_logs
}

/// The `Fell` act: the tree on `cell` cut down with the axe.
fn fell(bot: &mut Bot, cell: u32, s: &Sight, out: &mut Intent) -> Status {
    if !tree_stands(bot, s, cell) {
        info!("showcase: fell: the tree on cell {cell} is down");
        return Status::Done;
    }
    if s.screen != Screen::Playing {
        if (bot.act_s % 0.6) < s.dt * 1.5 {
            out.taps.push(KeyCode::Escape);
        }
        return Status::Running;
    }
    // The trunk's foot is the cell's generated ground, where the tree grew,
    // whatever has been dug under it since.
    let Some(base) = bot.record(s, cell).map(|r| {
        Vec3::from_slice(&r.direction_height[..3]).normalize()
            * (planet_radius() + r.direction_height[3])
    }) else {
        return Status::Fail(format!("no ground for cell {cell}"));
    };
    let up = base.normalize();
    let off = tangent(base - s.feet, s.up).length();
    // Stand a pace or two off the trunk; build up to its foot if it stands
    // higher.
    if off > 3.4 {
        let rise = (base - s.feet).dot(s.up);
        if rise > 1.5 && off < 5.0 && bot.phase_s > 6.0 {
            if bot.climb_s > 6.0 {
                bot.climb_s -= 6.0;
            }
            bot.climb(s, out);
            return Status::Running;
        }
        let away = tangent(s.feet - base, up).normalize_or(-s.heading);
        let _ = bot.walk_to(s, out, base + away * 1.7, 0.6);
        return Status::Running;
    }
    // The axe only once there: the walk takes its own hands (the two
    // fought over the tool wheel for minutes).
    if bot.fetch_tool(s, out, Some(Tool::Axe)) {
        return Status::Running;
    }
    bot.aim_at(s, out, base + up * 1.0);
    out.lmb = true;
    Status::Running
}

/// The goods a site is built of, which `Deposit` hauls into its crate.
const BUILDING_GOODS: [&str; 12] = [
    "planks",
    "log",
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
];

/// The `Deposit` act: the pack's building goods into the nearest site's
/// supply crate, a stack at a time through the chest panel, as a player
/// moves them.
fn deposit(bot: &mut Bot, s: &Sight, out: &mut Intent) -> Status {
    if bot.act_s > 120.0 {
        if s.screen == Screen::Pack {
            out.taps.push(KeyCode::Escape);
        }
        return Status::Fail("deposit took too long".into());
    }
    // The nearest crate, once.
    if bot.room_chest.is_none() {
        let best = s
            .save
            .records
            .of_kind(pbd_app::construction::SUPPLY_KIND)
            .filter_map(|r| r.read::<pbd_app::construction::Supply>())
            .filter_map(|c| {
                let at = bot.top_of(s, c.cell)?;
                Some((c, at, at.distance(s.feet)))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let Some((c, at, d)) = best else {
            return Status::Fail("no supply crate".into());
        };
        if d > 120.0 {
            return Status::Fail("no supply crate near".into());
        }
        bot.room_chest = Some((c.cell, usize::from(c.layer), at));
        bot.phase = 0;
        bot.phase_s = 0.0;
    }
    let Some((cell, layer, at)) = bot.room_chest else {
        return Status::Running;
    };
    let goods: Vec<Item> = BUILDING_GOODS
        .iter()
        .filter_map(|g| pbd_core::station::item_named(g))
        .collect();
    let next = (0..CARRIED).find(|&k| s.slots.get(k).is_some_and(|st| goods.contains(&st.item)));
    match bot.phase {
        0 => {
            if bot.walk_to(s, out, at, 2.2) == Walked::There {
                bot.next_phase();
            }
        }
        1 => {
            if s.screen == Screen::Pack {
                bot.next_phase();
                return Status::Running;
            }
            let aimed = bot.aim_at(s, out, at);
            if aimed && bot.phase_s > 0.4 && (bot.phase_s % 1.5) < s.dt * 1.5 {
                out.taps.push(KeyCode::KeyF);
            }
            if bot.phase_s > 12.0 {
                bot.phase = 0;
                bot.phase_s = 0.0;
            }
        }
        2 if bot.phase_s > 0.4 => match next {
            Some(k) => {
                bot.room_item = s.slots.get(k).map(|st| st.item);
                out.click = Some(Click::Cell(k));
                out.lmb_tap = true;
                bot.next_phase();
            }
            None => bot.phase = 4,
        },
        3 if bot.phase_s > 0.4 => {
            let chest = pbd_app::chests::read(s.save, cell, layer as u16);
            let held = bot.room_item;
            let into = chest.slots.iter().position(|slot| match (slot, held) {
                (None, _) => true,
                (Some(st), Some(h)) => st.item == h && st.count < st.item.stack_limit(),
                _ => false,
            });
            match into {
                Some(j) => {
                    out.click = Some(Click::Cell(CARRIED + j));
                    out.lmb_tap = true;
                    bot.phase = 2;
                    bot.phase_s = 0.0;
                }
                None => {
                    warn!("showcase: deposit: the crate is full");
                    if let Some(k) = next {
                        out.click = Some(Click::Cell(k));
                        out.lmb_tap = true;
                    }
                    bot.phase = 4;
                    bot.phase_s = 0.0;
                }
            }
        }
        4 => {
            if s.screen == Screen::Pack {
                if (bot.phase_s % 0.6) < s.dt * 1.5 {
                    out.taps.push(KeyCode::Escape);
                }
                return Status::Running;
            }
            info!("showcase: deposit: done");
            think::note("put the spare goods in the supply crate");
            bot.room_chest = None;
            return Status::Done;
        }
        _ => {}
    }
    Status::Running
}

/// The `Basin` act (`vehicle-yards`, "Plan: the bot's basin dig").
fn basin(bot: &mut Bot, max_s: f32, s: &Sight, out: &mut Intent) -> Status {
    super::construction::BOT_BASIN.store(true, std::sync::atomic::Ordering::Relaxed);
    if bot.act_s > max_s {
        return Status::Done;
    }
    if s.screen != Screen::Playing {
        if (bot.act_s % 0.6) < s.dt * 1.5 {
            out.taps.push(KeyCode::Escape);
        }
        return Status::Running;
    }
    // A tree being felled: the chop act's own walk and strokes, until the
    // axe has had its logs.
    if let Some(Goal::Tree(tree)) = bot.goal {
        // Down in the basin under a rim tree: out by a pillar first, which
        // is scaffolding here and crumbles when the yard is done.
        if s.now - bot.basin_tree_at > 45.0 {
            warn!("showcase: basin: the tree on cell {tree} out of reach; passed over");
            bot.gave_up.insert(tree);
            bot.goal = None;
            return Status::Running;
        }
        if let Some(base) = bot.top_of(s, tree)
            && (base - s.feet).dot(s.up) > 1.5
            && tangent(base - s.feet, s.up).length() < 6.0
        {
            // A roof over the pillar (the tree's own rooted block): a few
            // paces out from under it first.
            let refused = super::digging::NO_ROOM_ABOVE.load(std::sync::atomic::Ordering::Relaxed);
            if refused != bot.roof_seen.0 {
                bot.roof_seen = (refused, s.now + 3.0);
            }
            if s.now < bot.roof_seen.1 {
                let away = tangent(s.feet - base, s.up).normalize_or(-s.heading);
                bot.steer(s, out, away, 0.0);
                out.held.insert(KeyCode::KeyW);
                if (s.now % 1.0) < s.dt * 1.5 {
                    out.taps.push(KeyCode::Space);
                }
                return Status::Running;
            }
            if bot.climb_s > 6.0 {
                bot.climb_s -= 6.0;
            }
            bot.climb(s, out);
            return Status::Running;
        }
        // The axe in hand first: the chop reads a tree's wood by the tool
        // held, and with the pick it finds none left.
        if bot.fetch_tool(s, out, Some(Tool::Axe)) {
            return Status::Running;
        }
        let _ = chop(bot, &Until::Times(u32::MAX), s, out);
        return Status::Running;
    }
    // The pack kept near empty (owner, 2026-12-04: "the bot can never pick
    // anything up"): over half full, the spoil goes into the site's crate,
    // the nearest chest, before the next cell.
    let free = (0..CARRIED).filter(|&k| s.slots.get(k).is_none()).count();
    if free < CARRIED / 2 || bot.store_now {
        bot.store_now = true;
        if bot.make_room(s, out) {
            return Status::Running;
        }
        bot.store_now = false;
    }
    let digs = super::construction::YARD_DIGS
        .lock()
        .map(|d| d.clone())
        .unwrap_or_default();
    // The basin's shape, once: its top layer and its long axis from one end.
    if bot.basin_shape.is_none() && !digs.is_empty() {
        let top = digs.iter().map(|d| d.1).max().unwrap_or(0);
        let mut far = (digs[0].2, digs[0].2, 0.0f32);
        for a in &digs {
            for b in &digs {
                let d = tangent(a.2 - b.2, s.up).length();
                if d > far.2 {
                    far = (a.2, b.2, d);
                }
            }
        }
        let axis = tangent(far.1 - far.0, s.up).normalize_or(s.heading);
        info!("showcase: basin: top layer {top}, {:.0} m long", far.2);
        bot.basin_shape = Some((top, far.0, axis));
    }
    let Some((top, end, axis)) = bot.basin_shape else {
        if bot.act_s > 3.0 {
            info!("showcase: basin: nothing to dig");
            return Status::Done;
        }
        return Status::Running;
    };
    let kept =
        |d: &(u32, u16, Vec3)| stair_rank(d.2, end, axis, s.up).is_some_and(|r| d.1 + r <= top);
    let live: Vec<_> = digs
        .iter()
        .copied()
        .filter(|d| !bot.level_skip.contains(&d.0))
        .collect();
    let open: Vec<_> = live.iter().copied().filter(|d| !kept(d)).collect();
    // The stair last, from the top down, once the rest is gone.
    let pool = if open.is_empty() { live.clone() } else { open };
    let Some(high) = pool.iter().map(|d| d.1).max() else {
        // All dug: out by a step cut beyond the yard's end.
        let rim = planet_radius() + pbd_core::column::layer_altitude(usize::from(top) + 1);
        if s.feet.length() < rim - 0.5 && bot.act_s < max_s {
            // Out by a pillar: scaffolding inside a site, gone when it is
            // done; a pace from under a roof first.
            let refused = super::digging::NO_ROOM_ABOVE.load(std::sync::atomic::Ordering::Relaxed);
            if refused != bot.roof_seen.0 {
                bot.roof_seen = (refused, s.now + 3.0);
            }
            if s.now < bot.roof_seen.1 {
                bot.steer(s, out, axis, 0.0);
                out.held.insert(KeyCode::KeyW);
                return Status::Running;
            }
            if bot.climb_s > 6.0 {
                bot.climb_s -= 6.0;
            }
            bot.climb(s, out);
            return Status::Running;
        }
        // Out, with cells passed over (a rim tree): those again, now from
        // the rim, the trees with them.
        if !bot.level_skip.is_empty() {
            info!("showcase: basin: out; the cells passed over again");
            bot.level_skip.clear();
            bot.gave_up.clear();
            return Status::Running;
        }
        info!("showcase: basin: dug, and out");
        bot.level_skip.clear();
        return Status::Done;
    };
    let target = pool
        .iter()
        .copied()
        .filter(|d| d.1 == high)
        .min_by(|a, b| a.2.distance(s.feet).total_cmp(&b.2.distance(s.feet)))
        .expect("a piece of the highest layer");
    let (cell, layer, _) = target;
    if bot.level_cell != Some(cell) || bot.basin_layer != layer {
        bot.level_cell = Some(cell);
        bot.basin_layer = layer;
        bot.basin_walk = None;
        bot.phase = 0;
        bot.phase_s = 0.0;
    }
    let Some(dir) = pbd_core::cell_key::key_direction(cell) else {
        bot.level_skip.push(cell);
        return Status::Running;
    };
    // A tree standing on the cell: felled first.
    if let Some(r) = bot.record(s, cell)
        && pbd_core::flora::grows_tree(
            &pbd_app::planet::terrain_config().trees,
            r.spare[0],
            r.metadata[1],
        )
    {
        let taken: pbd_core::gather::TreeTaken = s
            .save
            .records
            .get(pbd_core::gather::TREE_KIND, u64::from(cell))
            .and_then(|rec| rec.read())
            .unwrap_or_default();
        if taken.logs < s.gather.0.axe_logs && !bot.gave_up.contains(&cell) {
            // Felled before any dig of its cell (owner, 2026-12-04: "bro you
            // gotta chop tree down first"): the Fell act, run next.
            info!("showcase: basin: felling the tree on cell {cell}");
            bot.gave_up.insert(cell);
            bot.injected.push_front(file::Act::Fell(cell));
            bot.injected_started = false;
            return Status::Running;
        }
    }
    let centre =
        dir * (planet_radius() + pbd_core::column::layer_altitude(usize::from(layer)) + 0.5);
    if bot.phase_s > 45.0 {
        warn!("showcase: basin: cell {cell} layer {layer} left for now");
        bot.level_skip.push(cell);
        bot.level_cell = None;
        return Status::Running;
    }
    let off = tangent(centre - s.feet, s.up).length();
    // Never in the cell being dug: a pace off it.
    if off < 1.1 {
        let away = tangent(s.feet - centre, s.up).normalize_or(-s.heading);
        bot.steer(s, out, -away, -0.7);
        out.held.insert(KeyCode::KeyS);
        return Status::Running;
    }
    if off > 2.6 {
        // No nearer in a few seconds (a wall, a ledge, the basin's side):
        // the get-out without a pillar, a step cut toward it and walked
        // up, as a player does (owner, 2026-12-04: "dude you are stuck,
        // escape routine"; the bot had walked at a wall for 167 s).
        let (anchor, since) = *bot.basin_walk.get_or_insert((off, s.now));
        if anchor - off > 1.0 {
            bot.basin_walk = Some((off, s.now));
        } else if s.now - since > 4.0 && (centre - s.feet).dot(s.up) > 1.5 {
            // Under it: a pillar up, scaffolding inside a site; out from
            // under a roof first.
            let refused = super::digging::NO_ROOM_ABOVE.load(std::sync::atomic::Ordering::Relaxed);
            if refused != bot.roof_seen.0 {
                bot.roof_seen = (refused, s.now + 3.0);
            }
            if s.now < bot.roof_seen.1 {
                bot.steer(s, out, centre - s.feet, 0.0);
                out.held.insert(KeyCode::KeyW);
                if (s.now % 1.0) < s.dt * 1.5 {
                    out.taps.push(KeyCode::Space);
                }
                return Status::Running;
            }
            if bot.climb_s > 6.0 {
                bot.climb_s -= 6.0;
            }
            bot.climb(s, out);
            if s.now - since > 30.0 {
                bot.level_skip.push(cell);
                bot.basin_walk = None;
            }
            return Status::Running;
        } else if s.now - since > 4.0 {
            if (s.now - since) as u32 % 2 == 0
                && (s.now - since) - ((s.now - since).floor()) < s.dt * 1.5
            {
                warn!(
                    "showcase: basin: no nearer in {:.0} s; cutting a step",
                    s.now - since
                );
            }
            // No step cut into the ground: that dug the bot's own pillars and
            // steps out again. A jump on toward it, and a pillar if it stands
            // higher (scaffolding, left until the yard is done).
            bot.steer(s, out, centre - s.feet, 0.0);
            out.held.insert(KeyCode::KeyW);
            if (bot.phase_s % 1.0) < s.dt * 1.5 {
                out.taps.push(KeyCode::Space);
            }
            if s.now - since > 20.0 {
                warn!("showcase: basin: cell {cell} out of reach; another first");
                bot.level_skip.push(cell);
                bot.basin_walk = None;
            }
            return Status::Running;
        }
        let _ = bot.walk_to(s, out, centre, 2.0);
        return Status::Running;
    }
    bot.basin_walk = None;
    let solid = digging::material_of(s.fine, s.save, (cell, usize::from(layer)))
        .is_some_and(|m| m != Material::Air && !m.is_water());
    bot.aim_at(s, out, centre);
    if solid {
        if bot.fetch_tool(s, out, Some(Tool::Pickaxe)) {
            return Status::Running;
        }
        out.lmb = true;
    } else if (bot.phase_s % 0.5) < s.dt * 1.5 {
        // Open already: marked dug with F.
        out.taps.push(KeyCode::KeyF);
    }
    Status::Running
}

/// The `Site` act: the construction site near built as a player builds it.
fn site(bot: &mut Bot, max_s: f32, s: &Sight, out: &mut Intent) -> Status {
    super::construction::BOT_SITE.store(true, std::sync::atomic::Ordering::Relaxed);
    if bot.act_s > max_s {
        info!("showcase: site: {max_s:.0} s spent");
        return Status::Done;
    }
    if s.screen != Screen::Playing {
        if (bot.act_s % 0.6) < s.dt * 1.5 {
            out.taps.push(KeyCode::Escape);
        }
        return Status::Running;
    }
    // The game's own refusal, read by its cause (owner: "your bot should
    // read this text"): never strike a refused piece again.
    let refused = super::construction::BOT_REFUSED
        .lock()
        .ok()
        .and_then(|r| *r);
    let wanting = super::construction::BOT_WANT.lock().ok().and_then(|w| *w);
    if let Some(r) = refused
        && wanting != Some(r)
    {
        if let Ok(mut w) = super::construction::BOT_WANT.lock() {
            *w = Some(r);
        }
        info!("showcase: site: game says {}; going there", r.key());
        think::note(format!("game says: {}, going to it", r.text()));
        bot.goal = None;
        bot.phase = 0;
        bot.phase_s = 0.0;
        return Status::Running;
    }
    static TREE_SEEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
    let tree = super::digging::TREE_FIRST.load(std::sync::atomic::Ordering::Relaxed);
    if tree != u32::MAX && TREE_SEEN.swap(tree, std::sync::atomic::Ordering::Relaxed) != tree {
        info!("showcase: site: game says cut down the tree first; felling on cell {tree}");
        think::note("game says: cut down the tree first, felling it");
        bot.injected.push_front(file::Act::Fell(tree));
        bot.injected_started = false;
        return Status::Running;
    }
    let Some((tick, dug)) = s.site_tick else {
        if bot.act_s > 3.0 {
            info!("showcase: site: no piece left near");
            return Status::Done;
        }
        return Status::Running;
    };
    // A new piece ticked: walk to it.
    let moved = match bot.goal {
        Some(Goal::Point(at, _)) => at.distance(tick) > 0.3,
        _ => true,
    };
    if moved {
        bot.goal = Some(Goal::Point(tick, tick));
        bot.phase = 0;
        bot.phase_s = 0.0;
    }
    // Beside it but far above or below (on a pillar over the basin, or
    // down in it under a piece on the rim): F reaches about four metres,
    // so dig down through the floor, or build up, first.
    let rise = (tick - s.feet).dot(s.up);
    if bot.phase > 0 && tangent(tick - s.feet, s.up).length() < 3.0 {
        if rise < -2.5 && bot.phase_s < 20.0 {
            if bot.fetch_tool(s, out, Some(Tool::Pickaxe)) {
                return Status::Running;
            }
            bot.steer(s, out, s.heading, -1.5);
            out.lmb = true;
            return Status::Running;
        }
        // Under a rim piece out of reach: walk back off it, to cut up.
        if rise > 3.5 {
            bot.phase = 0;
            bot.phase_s = 16.0;
        }
    }
    // No phase runs for ever (2026-12-04: five minutes digging down
    // under a piece in the sea cut): replan from where it stands.
    if bot.phase_s > 90.0 {
        warn!("showcase: site: 90 s on one piece; replanning");
        think::note("90 s on one piece, picking again");
        bot.goal = None;
        bot.phase = 0;
        bot.phase_s = 0.0;
        return Status::Running;
    }
    match bot.phase {
        0 => {
            // A planned edge piece is struck from its stand point (run74).
            if let Some(stand) = super::bot_build::plan_stand().map(|two| {
                // The open one of the two sides, at the piece's layer.
                let open = |&(k, l, _): &(u32, u16, Vec3)| {
                    digging::material_of(s.fine, s.save, (k, usize::from(l)))
                        .is_none_or(|m| m == Material::Air || m.is_water())
                };
                two.iter().find(|c| open(c)).unwrap_or(&two[0]).2
            }) {
                let off = tangent(stand - s.feet, s.up).length();
                let up = (stand - s.feet).dot(s.up);
                // Reached in height too: the walk alone counts the ground's
                // distance, and stood on the bank 7 m over the gate.
                let there = off < 1.0 && up.abs() < 1.5;
                super::bot_build::at_stand(there);
                if there {
                    bot.next_phase();
                } else {
                    let _ = bot.walk_to(s, out, stand, 0.5);
                }
                return Status::Running;
            }
            let off = tangent(tick - s.feet, s.up).length();
            // F reaches about four metres: near enough, and near its
            // height, is there (2026-12-04: held 3.3 m off by the crate,
            // the get-out routine run five times over).
            if off < 2.6
                || (off < 3.6 && rise.abs() < 2.0)
                || bot.walk_to(s, out, tick, 2.4) == Walked::There
            {
                bot.next_phase();
            } else if bot.phase_s > 10.0
                && rise <= 1.2
                && bot.unstick.is_none()
                && bot.think_anchor.is_some_and(|(at, t)| {
                    s.now - t > 4.0 && tangent(s.feet - at, s.up).length() < 0.3
                })
            {
                // Standing still with the piece level or below: the shared
                // get-out routine (pillar, step, dig up), then replan. Never a
                // tunnel cut at any height (875486fd dug into hillsides).
                let cause = if s.f_offer {
                    "something in the way it can use (F is offered)"
                } else if rise < -1.0 {
                    "the piece is below, in a pit it cannot step into"
                } else {
                    "a bank or block in the way the walk does not climb"
                };
                warn!(
                    "BOT_STUCK step=site expected=walk to the piece {off:.1} m off, {rise:.1} m up saw=no movement for 4 s cause={cause}"
                );
                think::note(format!(
                    "stuck on site: expected to reach the piece {off:.1} m off, did not move in 4 s; likely {cause}"
                ));
                let alt = s.feet.length() - planet_radius();
                bot.start_unstick(StuckBy::Held, s, alt);
                bot.goal = None;
            } else if bot.phase_s > 10.0 && rise > 1.2 {
                // Walled in below it (the basin's side): cut a stair up the
                // wall toward it, as a player does; a pillar would fill the
                // basin it is digging.
                if bot.fetch_tool(s, out, Some(Tool::Pickaxe)) {
                    return Status::Running;
                }
                bot.steer(s, out, tick - s.feet, 0.25);
                out.lmb = true;
                out.held.insert(KeyCode::KeyW);
                if (bot.phase_s % 1.0) < s.dt * 1.5 {
                    out.taps.push(KeyCode::Space);
                }
            } else if bot.phase_s > 60.0 {
                warn!("showcase: site: the next piece out of reach; again");
                bot.goal = None;
            }
        }
        // A dig piece is dug with the tool in hand, aimed a little under its
        // mark; any other is struck with F held until it stands.
        _ if dug => {
            // A tree standing on the cell is felled first ("Cut down the
            // tree first"): the second half of every 20 s on a piece, the
            // axe at its trunk.
            if (bot.phase_s % 20.0) > 10.0 {
                if bot.fetch_tool(s, out, Some(Tool::Axe)) {
                    return Status::Running;
                }
                bot.aim_at(s, out, tick + s.up * 1.2);
                out.lmb = true;
                return Status::Running;
            }
            // The pick in hand: the basin is stone and ore under the sand.
            if bot.fetch_tool(s, out, Some(Tool::Pickaxe)) {
                return Status::Running;
            }
            // Standing in the piece's own cell: off it first, or the aim
            // finds nothing to dig or mark.
            if tangent(tick - s.feet, s.up).length() < 1.3 && (tick - s.feet).dot(s.up) > -0.6 {
                let away = tangent(s.feet - tick, s.up).normalize_or(-s.heading);
                bot.steer(s, out, -away, -0.6);
                out.held.insert(KeyCode::KeyS);
                if (bot.phase_s % 1.0) < s.dt * 1.5 {
                    out.taps.push(KeyCode::Space);
                }
                return Status::Running;
            }
            // Under the mark to dig it; at the mark itself to mark an open
            // cell done with F.
            // Long enough under the mark for ore to break (5.5 s), then a second to mark.
            let open = (bot.phase_s % 10.0) > 9.0;
            bot.aim_at(s, out, if open { tick } else { tick - s.up * 0.4 });
            out.lmb = !open;
            // A cell already open (water let in, an earlier dig) is marked
            // done with F.
            if open && (bot.phase_s % 0.5) < s.dt * 1.5 {
                out.taps.push(KeyCode::KeyF);
            }
            // Stuck on one: step back and come at it again.
            if bot.phase_s > 60.0 {
                warn!("showcase: site: a dig piece would not dig; again");
                bot.goal = None;
            }
        }
        _ => {
            // Standing where the piece goes: F offers nothing from inside it
            // (2026-12-04, "next piece 0 m" for 30 s): step off it first.
            if tangent(tick - s.feet, s.up).length() < 1.6 && bot.phase_s < 25.0 && !s.f_offer {
                let away = tangent(s.feet - tick, s.up).normalize_or(-s.heading);
                bot.steer(s, out, -away, 0.0);
                out.held.insert(KeyCode::KeyS);
                return Status::Running;
            }
            bot.aim_at(s, out, tick);
            if s.f_offer {
                out.held.insert(KeyCode::KeyF);
            }
            if bot.phase_s > 30.0 {
                warn!(
                    "showcase: site: piece at {tick:?} would not build (F offer {}); replanning",
                    s.f_offer
                );
                think::note("a piece would not build, picking again");
                bot.goal = None;
                bot.phase = 0;
                bot.phase_s = 0.0;
            }
        }
    }
    Status::Running
}

fn use_at(bot: &mut Bot, name: &str, s: &Sight, out: &mut Intent) -> Status {
    let Some(Item::Block(material)) = pbd_core::station::item_named(&format!("block:{name}"))
    else {
        return Status::Fail(format!("no block {name}"));
    };
    let Some((cell, layer, at)) = bot.stations(s, material) else {
        return Status::Fail(format!("no {name} placed"));
    };
    // In the world, the pack shut (validation pass 3: the select of the sea
    // bucket left the pack open and the walk to the still never went).
    if s.screen != Screen::Playing {
        if (bot.act_s % 0.6) < s.dt * 1.5 {
            out.taps.push(KeyCode::Escape);
        }
        return Status::Running;
    }
    match bot.phase {
        0 => {
            if bot.walk_to(s, out, at, 2.0) == Walked::There {
                bot.next_phase();
            }
        }
        1 => {
            bot.aim_at(s, out, at + s.up * 0.3);
            if bot.aimed_cell(s) == Some((cell, layer)) && bot.phase_s > 0.3 {
                out.taps.push(KeyCode::KeyF);
                info!("showcase: F at the {name} in cell {cell} layer {layer}");
                bot.next_phase();
            } else if bot.phase_s > 3.0 {
                bot.phase = 0;
                bot.phase_s = 0.0;
                bot.walk_anchor = None;
            }
        }
        _ if bot.phase_s > 1.0 => return Status::Done,
        _ => {}
    }
    if bot.act_s > 120.0 {
        return Status::Fail(format!("never reached the {name}"));
    }
    Status::Running
}

/// Dry ground a few metres off, never the sea: of sixteen headings at ten
/// metres, the one with the highest ground that is not a climb, turned
/// from the heading where it can be; the way inland when the bot is in the
/// water.
/// The `Mark` act: open the map, put the pointer on dry ground `metres`
/// away, right-click it, and close the map, as a player marks a place
/// (`starter-missions` G5).
fn mark(bot: &mut Bot, metres: f32, at: Option<Vec3>, s: &Sight, out: &mut Intent) -> Status {
    match bot.phase {
        0 => {
            let Some(goal) = at.or_else(|| far_dry_ground(s, metres)) else {
                return Status::Fail(format!("no dry ground {metres} m away"));
            };
            bot.mark_goal = Some(goal);
            if s.screen != Screen::Map {
                out.taps.push(KeyCode::KeyM);
            }
            bot.next_phase();
            Status::Running
        }
        1 if bot.phase_s > 0.8 && s.screen == Screen::Map => {
            let (Some(view), Some(size), Some(goal)) = (s.map_view, s.window, bot.mark_goal) else {
                return Status::Fail("the map is not up".into());
            };
            let at = view
                .clamped(size)
                .to_screen(pbd_core::geo::project(goal), size);
            out.pointer = Some(at);
            bot.next_phase();
            Status::Running
        }
        2 if bot.phase_s > 0.3 => {
            out.rmb_tap = true;
            bot.next_phase();
            Status::Running
        }
        3 if bot.phase_s > 1.0 => {
            let set = super::map_screen::marks_of(s.save)
                .last()
                .zip(bot.mark_goal)
                .is_some_and(|(m, goal)| m.direction().distance(goal.normalize()) < 0.01);
            if !set {
                return Status::Fail("the right click set no waypoint".into());
            }
            out.taps.push(KeyCode::KeyM);
            bot.next_phase();
            Status::Running
        }
        4 if bot.phase_s > 0.4 && s.screen != Screen::Map => Status::Done,
        _ => Status::Running,
    }
}

/// Dry ground `metres` from the feet with dry ground all the way to it, the
/// bearing nearest the way the bot faces first; `None` when no bearing of
/// sixteen has it.
fn far_dry_ground(s: &Sight, metres: f32) -> Option<Vec3> {
    let east = Vec3::Y.cross(s.up).normalize_or(Vec3::X);
    let north = s.up.cross(east);
    // Dry at the end and mostly dry on the way: the route goes round or
    // wades a creek, so a straight line need not be dry all the way (a
    // pasture by the sea had no such line in 16 bearings).
    (0..32)
        .filter_map(|k| {
            let a = k as f32 / 32.0 * std::f32::consts::TAU;
            let along = east * a.cos() + north * a.sin();
            let at = |m: f32| {
                let t = m / planet_radius();
                (s.up * t.cos() + along * t.sin()).normalize()
            };
            let wet = (1..=20)
                .filter(|&i| surface_height(at(metres * i as f32 / 20.0)) <= 0.5)
                .count();
            let dry = surface_height(at(metres)) > 0.5
                && surface_height(at(metres * 0.95)) > 0.5
                && wet <= 3;
            dry.then(|| (at(metres), signed_angle(s.heading, along, s.up).abs()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(d, _)| d)
}

fn dry_ground(s: &Sight) -> Vec3 {
    let east = Vec3::Y.cross(s.up).normalize_or(Vec3::X);
    let north = s.up.cross(east);
    let here = surface_height(s.up);
    (0..16)
        .map(|k| {
            let a = k as f32 / 16.0 * std::f32::consts::TAU;
            let along = east * a.cos() + north * a.sin();
            let d = (s.up * planet_radius() + along * 10.0).normalize();
            let h = surface_height(d);
            let turn = signed_angle(s.heading, along, s.up).abs();
            let score = if h < 0.5 {
                -100.0
            } else {
                -(h - here - 1.0).abs() - turn * 0.5
            };
            (d * (planet_radius() + h.max(0.0)), score)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(s.feet, |(p, _)| p)
}

/// A dry shore cell with deep water beside it (`DeepShore`): the stand at
/// 0.3 to 3 m above the sea (a beach, not a cliff), and the ground 2.5 m and 5 m on toward the
/// sea both more than two layers under it. Returns the water (at the sea's
/// level, 3 m on) and the stand.
/// How deep by the height field the water beside a deep shore is: three
/// layers (a height of -3) and more. Run 9 asked 3.5 m because the bed was
/// read up to half a layer off (`walking::water_to_bed`, fixed in run 10);
/// read on the layer's top, -3 is three layers, a layer's margin over two.
const DEEP_SHORE_M: f32 = 2.5;

fn deep_shore(s: &Sight) -> Option<(Vec3, Vec3)> {
    let up = s.up;
    let east = Vec3::Y.cross(up).normalize_or(Vec3::X);
    let north = up.cross(east);
    let mut steepest: Option<(f32, f32)> = None;
    for r in (0..600).step_by(2) {
        let r = r as f32;
        // One sample every 2 m round the ring (a beach cell is 2.8 m).
        let ring = ((r * 3.2) as usize).max(72);
        for a in 0..ring {
            let a = a as f32 / ring as f32 * std::f32::consts::TAU;
            let along = east * a.cos() + north * a.sin();
            let at = |m: f32| (up * planet_radius() + along * m).normalize();
            if surface_height(at(r)) > 0.3 {
                let next = surface_height(at(r + 3.0));
                if steepest.is_none_or(|b| next < b.0) {
                    steepest = Some((next, r));
                }
            }
            // A beach or a bank up to 10 m over the sea (run 9: the nearest
            // beach was 118-134 m off and the walk there never arrived; a
            // bank over deep water is a fall without a pillar).
            // The water two layers deep to its bed: the height field's -2 m read
            // 1.6-1.8 m from the sheet to the bed (run 9), one layer.
            if (0.3..10.0).contains(&surface_height(at(r)))
                && surface_height(at(r + 3.0)) < -DEEP_SHORE_M
                && surface_height(at(r + 5.0)) < -DEEP_SHORE_M
            {
                let stand = at(r) * (planet_radius() + surface_height(at(r)));
                info!(
                    "showcase: a shore beside deep water {r:.0} m off, {:.1} m above the sea",
                    surface_height(at(r))
                );
                return Some((at(r + 3.0) * planet_radius(), stand));
            }
        }
    }
    info!("showcase: no deep shore; the steepest {steepest:?} (depth beside, m off)");
    None
}

/// The sea's edge nearest the feet: a point on the water and where to stand
/// to cast at it.
fn shore(s: &Sight, fresh: bool) -> Option<(Vec3, Vec3)> {
    let up = s.up;
    let east = Vec3::Y.cross(up).normalize_or(Vec3::X);
    let north = up.cross(east);
    if fresh {
        return fresh_shore(s, east, north);
    }
    for r in (4..900).step_by(3) {
        let r = r as f32;
        let mut best: Option<(Vec3, f32)> = None;
        for a in 0..48 {
            let a = a as f32 / 48.0 * std::f32::consts::TAU;
            let along = east * a.cos() + north * a.sin();
            // Open water: this point and the next eight metres on are all
            // sea, not a damp hollow at the foot of a bank, and as deep as
            // the cast asks (`hold_for_water`, 1.5 m; 2026-11-21: a lagoon
            // 0.6 m deep passed here, then no cast found water deep enough).
            let open = [0.0_f32, 4.0, 8.0].iter().all(|k| {
                surface_height((up * planet_radius() + along * (r + k)).normalize()) < -1.6
            });
            if open {
                let turn = signed_angle(s.heading, along, up).abs();
                if best.is_none_or(|b| turn < b.1) {
                    best = Some((along, turn));
                }
            }
        }
        if let Some((along, _)) = best {
            // Step back toward the feet until the ground is dry.
            let mut stand = r - 5.0;
            while stand > 0.0 {
                let d = (up * planet_radius() + along * stand).normalize();
                if surface_height(d) > 0.3 {
                    break;
                }
                stand -= 1.0;
            }
            let water = (up * planet_radius() + along * (r + 4.0)).normalize() * planet_radius();
            let ground = (up * planet_radius() + along * stand.max(0.0)).normalize();
            let ground = ground * (planet_radius() + surface_height(ground).max(0.0));
            info!("showcase: the sea is {r:.0} m off");
            return Some((water, ground));
        }
    }
    None
}

/// The nearest river or lake bank in the live ground: water standing at
/// least 0.6 m above the sea (what a catch counts as fresh) and one layer
/// deep (0.9 m): a swamp's pools are one layer, as are a sixth of a river's
/// reaches, and river fish live from 0.2 m down (`fishing-anywhere` design
/// 6; at 1.2 m every swamp pool was passed by for a lake 240 m off),
/// the stand the dry cell before it on the same bearing.
/// The nearest river or lake water the map (M) shows from `up`, a unit
/// direction: rings 25 m apart out to 4 km, a bearing every 2 m, read with
/// the map's own test (`pbd_core::map::river_water`). `None` with none.
fn map_fresh_water(up: Vec3) -> Option<Vec3> {
    let cfg = pbd_app::planet::terrain_config();
    let east = Vec3::Y.cross(up).normalize_or(Vec3::X);
    let north = up.cross(east);
    for r in (25..4000).step_by(25) {
        let r = r as f32;
        // No river's banks within the ring: nothing on it to read.
        if !pbd_core::rivers::near(cfg, up, r + 25.0) {
            continue;
        }
        // A sample every two metres round the ring: a river is a few
        // metres wide, and 72 round a ring 500 m out are 44 m apart (day
        // pass 2026-12-01: "the map's nearest none" with a river 665 m long
        // beside the start).
        let n = ring_samples(r);
        for a in 0..n {
            let a = a as f32 / n as f32 * std::f32::consts::TAU;
            let d = (up * planet_radius() + (east * a.cos() + north * a.sin()) * r).normalize();
            if pbd_core::map::river_water(cfg, d) {
                return Some(d);
            }
        }
    }
    None
}

/// The nearest water the live ground holds within 120 m that a drink
/// counts as fresh, whatever its bank: the way to walk when no bank near is
/// low enough.
fn live_fresh_water(s: &Sight) -> Option<Vec3> {
    let up = s.up;
    let east = Vec3::Y.cross(up).normalize_or(Vec3::X);
    let north = up.cross(east);
    for r in (6..120).step_by(3) {
        let r = r as f32;
        for a in 0..96 {
            let a = a as f32 / 96.0 * std::f32::consts::TAU;
            let d = (up * planet_radius() + (east * a.cos() + north * a.sin()) * r).normalize();
            let (ground, top) = pbd_app::river_walk::cell_heights(Some(s.contact), d);
            if top > 0.6
                && top - ground > 0.9
                && s.contact
                    .column_water(d * (planet_radius() + 400.0))
                    .is_some()
            {
                return Some(d);
            }
        }
    }
    None
}

/// The surface of the nearest live water within `within` metres of the
/// feet that a drink can take (a layer deep or more), if any.
fn live_water_near(s: &Sight, within: f32) -> Option<Vec3> {
    let up = s.up;
    let east = Vec3::Y.cross(up).normalize_or(Vec3::X);
    let north = up.cross(east);
    let mut r = 0.8;
    while r <= within {
        for a in 0..24 {
            let a = a as f32 / 24.0 * std::f32::consts::TAU;
            let d = (s.feet + (east * a.cos() + north * a.sin()) * r).normalize();
            let (ground, top) = pbd_app::river_walk::cell_heights(Some(s.contact), d);
            if top - ground > 0.5
                && s.contact
                    .column_water(d * (planet_radius() + 400.0))
                    .is_some()
            {
                return Some(d * (planet_radius() + top));
            }
        }
        r += 0.7;
    }
    None
}

/// Samples round a ring `r` metres out: one every two metres, 72 at least.
fn ring_samples(r: f32) -> u32 {
    ((std::f32::consts::TAU * r / 2.0).ceil() as u32).max(72)
}

/// `Fresh`: the highest a bank may stand over the water it leads to, m. The
/// drink looks down at [`DRINK_PITCH`] with a 3 m reach from an eye 1.6 m
/// up, so water much more than a layer and a half under the feet is out of
/// reach from the bank.
const FRESH_BANK_M: f32 = 1.5;

fn fresh_shore(s: &Sight, east: Vec3, north: Vec3) -> Option<(Vec3, Vec3)> {
    let up = s.up;
    let at = |along: Vec3, m: f32| (up * planet_radius() + along * m).normalize();
    let heights = |d: Vec3| pbd_app::river_walk::cell_heights(Some(s.contact), d);
    // Only water the live ground holds (overnight 5: a column not yet
    // loaded fell back to the generated river's height, and the walk was
    // led to a dry hollow at 11.323 S 23.029 W where F found no water).
    let live = |d: Vec3| {
        s.contact
            .column_water(d * (planet_radius() + 400.0))
            .is_some()
    };
    let open = |d: Vec3| {
        let (ground, top) = heights(d);
        live(d) && top > 0.6 && top - ground > 0.9
    };
    // The dry stand before the water on a bearing, m from the feet, if the
    // bank there is low enough for the drink's reach to meet the water.
    let stand_for = |along: Vec3, r: f32| {
        let mut stand = r - 2.0;
        while stand > 0.0 {
            let (ground, top) = heights(at(along, stand));
            if top - ground < 0.05 {
                break;
            }
            stand -= 1.0;
        }
        let water = heights(at(along, r + 1.0)).1;
        let bank = heights(at(along, stand.max(0.0))).0;
        (bank - water < FRESH_BANK_M).then_some(stand)
    };
    for r in (4..400).step_by(2) {
        let r = r as f32;
        let mut best: Option<(Vec3, f32, f32)> = None;
        for a in 0..64 {
            let a = a as f32 / 64.0 * std::f32::consts::TAU;
            let along = east * a.cos() + north * a.sin();
            if open(at(along, r)) && open(at(along, r + 2.0)) {
                let turn = signed_angle(s.heading, along, up).abs();
                if best.is_none_or(|b| turn < b.1)
                    && let Some(stand) = stand_for(along, r)
                {
                    best = Some((along, turn, stand));
                }
            }
        }
        if let Some((along, _, stand)) = best {
            let d = at(along, r + 1.0);
            let water = d * (planet_radius() + heights(d).1);
            let g = at(along, stand.max(0.0));
            let ground = g * (planet_radius() + heights(g).0);
            info!("showcase: fresh water {r:.0} m off");
            return Some((water, ground));
        }
    }
    None
}

/// Whether the walker stands in water: the block at its feet, as the live
/// ground has it (a bait hole the sea has flowed into is water, whatever the
/// generated ground says). No one fishes from in the water.
/// How steeply the bot looks down walking on to drink: the reach (3 m)
/// then finds water about 1.7 m under the eye and 2.5 m ahead (steeper,
/// -1.2, met the bank at the feet and never the water: overnight 4).
const DRINK_PITCH: f32 = -0.6;

/// One frame of a drink's approach: walk on, hold up, or drink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DrinkStep {
    forward: bool,
    back: bool,
    rise: bool,
    drink: bool,
}

/// The approach to a drink (overnight 4): on until F would drink, never on
/// with the eyes under, and up for air while they are. Wet feet alone do
/// not stop it: the bot's cell read wet feet on a shore where F found no
/// water, and the walk stood there 25 s.
///
/// Overnight 6: with the water the shore act found (`near`, its distance
/// along the ground, m), the walk stops at the bank: it steps on only while
/// that water is more than [`DRINK_NEAR_M`] off and the feet are dry, and
/// eyes under it backs out.
fn drink_step(can_drink: bool, feet_wet: bool, eye_wet: bool, near: Option<f32>) -> DrinkStep {
    let walk_on = match near {
        Some(m) => m > DRINK_NEAR_M && !feet_wet,
        None => true,
    };
    DrinkStep {
        forward: !can_drink && !eye_wet && walk_on,
        back: eye_wet,
        rise: eye_wet,
        drink: can_drink && !eye_wet,
    }
}

/// How near the water's top the drink walks along the ground before it
/// only looks, m: from 1.6 m up the 3 m reach meets it from there.
const DRINK_NEAR_M: f32 = 1.6;

fn feet_wet(s: &Sight) -> bool {
    let Some(c) = s.contact.finest_cell(s.up) else {
        return false;
    };
    let key = s.fine.set.finest_records()[c].key();
    let altitude = s.feet.length() - planet_radius();
    pbd_core::column::layer_at(altitude + 0.3)
        .and_then(|l| digging::material_of(s.fine, s.save, (key, l)))
        .is_some_and(|m| m.is_water())
}

/// Whether the eye is in water: the layer at the eye's height in the
/// finest cell under it holds water.
fn eye_wet(s: &Sight) -> bool {
    let Some(c) = s.contact.finest_cell(s.up) else {
        return false;
    };
    let key = s.fine.set.finest_records()[c].key();
    let altitude = s.eye.length() - planet_radius();
    pbd_core::column::layer_at(altitude)
        .and_then(|l| digging::material_of(s.fine, s.save, (key, l)))
        .is_some_and(|m| m.is_water())
}

/// Where a float cast from `from` along `look`, after the button was held
/// `hold` seconds, comes down, as the game flies it (`fishing::Line::step`):
/// the charge's speed along the look and its lift, under gravity, until it
/// meets the water's top or dry ground on the live hexes. The landing point,
/// and the water's depth there (nought on dry ground).
fn landing(s: &Sight, from: Vec3, look: Vec3, hold: f32) -> (Vec3, f32) {
    let f = s.fishing;
    let power = (hold / f.charge_s).clamp(0.0, 1.0);
    let lerp = |(a, b): (f32, f32)| a + (b - a) * power;
    let g = pbd_app::sea::surface_gravity();
    let mut at = from;
    let mut v = look.normalize_or(s.up) * lerp(f.speed_mps) + at.normalize() * lerp(f.lift_mps);
    let dt = 1.0 / 60.0;
    for _ in 0..600 {
        let up = at.normalize();
        v -= up * g * dt;
        at += v * dt;
        let (ground, top) = pbd_app::river_walk::cell_heights(Some(s.contact), up);
        let r = at.length() - planet_radius();
        if r <= top {
            return (at, (top - ground).max(0.0));
        }
    }
    (at, 0.0)
}

/// The shortest hold, s, whose float lands in water at least `depth` deep
/// and four metres off: a cast just far enough, as a player makes it, not
/// every one at full strength (owner, 2026-11-19); `None` when no hold does
/// from this look.
fn hold_for_water(s: &Sight, look: Vec3, depth: f32) -> Option<f32> {
    let from = s.eye;
    (1..=24)
        .map(|k| k as f32 / 24.0 * s.fishing.charge_s)
        .find(|&hold| {
            let (at, deep) = landing(s, from, look, hold);
            deep >= depth && tangent(at - s.feet, s.up).length() > 4.0
        })
}

/// The stand moved this many metres inland, away from `water`.
fn inland(stand: Vec3, water: Vec3, up: Vec3, metres: f32) -> Vec3 {
    let away = tangent(stand - water, up).normalize_or_zero();
    let moved = (stand + away * metres).normalize();
    moved * (planet_radius() + surface_height(moved).max(0.0))
}

/// Fish: to the shore, face the water, cast, watch the float, hook on the
/// bite, reel with the tension, again until.
fn fish(bot: &mut Bot, until: &Until, s: &Sight, out: &mut Intent) -> Status {
    use pbd_core::fishing::Phase;
    // No bait, no cast (the game says "Needs bait"): said at once, not
    // after forty casts the game refused.
    if carried(s.slots, "bait") == 0 && s.fishery.is_none_or(|f| f.line.phase == Phase::Ready) {
        return Status::Fail("out of bait".into());
    }
    // The rod back in hand (a walk that dug its way put the shovel there).
    if s.tools.held() != Some(Tool::Rod) {
        if !s.tools.tools().contains(&Tool::Rod) {
            return Status::Fail("no rod".into());
        }
        bot.fetch_tool(s, out, Some(Tool::Rod));
        return Status::Running;
    }
    let caught = s.tally.caught - bot.mark.caught;
    if caught > bot.count {
        bot.count = caught;
    }
    let phase = s.fishery.map(|f| f.line.phase);
    if bot.until_met(s, until) && phase.is_none_or(|p| p == Phase::Ready) {
        return Status::Done;
    }
    match bot.phase {
        0 => {
            let Some((water, stand)) = shore(s, bot.fresh) else {
                return Status::Fail("no shore found".into());
            };
            bot.goal = Some(Goal::Point(water, stand));
            bot.next_phase();
        }
        1 => {
            let Some(Goal::Point(_, stand)) = bot.goal else {
                bot.phase = 0;
                return Status::Running;
            };
            match bot.walk_to(s, out, stand, 1.2) {
                Walked::There if feet_wet(s) => {
                    // In the water: back up the shore and try again.
                    if let Some(Goal::Point(water, stand)) = bot.goal {
                        info!("showcase: standing in water at the shore; two metres inland");
                        bot.goal = Some(Goal::Point(water, inland(stand, water, s.up, 2.0)));
                    }
                }
                Walked::There => bot.next_phase(),
                _ if bot.phase_s > 120.0 => return Status::Fail("never reached the shore".into()),
                _ => {}
            }
        }
        2 => {
            // Face the water, a little down, and cast.
            let Some(Goal::Point(water, stand)) = bot.goal else {
                bot.phase = 0;
                return Status::Running;
            };
            // The bearing from the stand out to the water, wherever the feet
            // ended up: a bot that waded past the point still faces the sea.
            let toward = tangent(water - stand, s.up);
            if bot.steer(s, out, toward, -0.12) && bot.phase_s > 0.5 {
                // Where would the float land? Only cast at water: a hold that
                // lands it in water half a metre deep or more, else another
                // bearing along the shore, else another stand.
                match hold_for_water(s, s.look, 1.5) {
                    Some(hold) => {
                        bot.cast_hold = hold;
                        bot.cast_turns = 0;
                        bot.next_phase();
                    }
                    None if bot.cast_turns % 100 < 8 => {
                        bot.cast_turns += 1;
                        let k = (bot.cast_turns % 100) as f32;
                        let side = if bot.cast_turns.is_multiple_of(2) {
                            1.0
                        } else {
                            -1.0
                        };
                        let turned =
                            Quat::from_axis_angle(s.up, side * 0.35 * k.div_euclid(2.0).max(1.0))
                                * (water - stand);
                        info!(
                            "showcase: no water where the float would land; turning along the shore"
                        );
                        bot.goal = Some(Goal::Point(stand + turned, stand));
                        bot.phase_s = 0.0;
                    }
                    // Every bearing tried from here: fifteen metres along the
                    // shore and try again (a pit of its own bait digging, a
                    // bank in the way), four stands at most.
                    // Ten stands, the later ones further apart: a shallow bay
                    // runs on for more than four short steps (2026-11-21:
                    // four stands in one bay, then "no water within a cast").
                    None if bot.cast_turns / 100 < 10 => {
                        let step = if bot.cast_turns / 100 < 3 { 15.0 } else { 40.0 };
                        let along =
                            s.up.cross(tangent(water - stand, s.up)).normalize_or_zero() * step;
                        let moved = (stand + along).normalize();
                        let next = moved * (planet_radius() + surface_height(moved).max(0.0));
                        info!(
                            "showcase: no water within a cast here; fifteen metres along the shore"
                        );
                        bot.cast_turns = (bot.cast_turns / 100 + 1) * 100;
                        bot.goal = Some(Goal::Point(water + along, next));
                        bot.phase = 1;
                        bot.phase_s = 0.0;
                    }
                    None => return Status::Fail("no water within a cast of this shore".into()),
                }
            }
        }
        3 if feet_wet(s) => {
            bot.phase = 1;
            bot.phase_s = 0.0;
        }
        3 => {
            // Charge: the button held as long as lands the float on water,
            // then let go.
            out.lmb = bot.phase_s < bot.cast_hold;
            if bot.phase_s > bot.cast_hold + 0.2 {
                bot.line_was_out = false;
                bot.next_phase();
            }
        }
        _ => {
            let Some(phase) = phase else {
                return Status::Running;
            };
            let line = &s.fishery.expect("a fishery").line;
            match phase {
                Phase::Bite => {
                    bot.bite_s += s.dt;
                    // A player's reaction time.
                    if bot.bite_s > 0.25 && !bot.tap_lmb_down {
                        out.lmb_tap = true;
                    }
                }
                Phase::Hooked => {
                    bot.bite_s = 0.0;
                    if bot.stilled.insert("hooked") {
                        bot.want_still = true;
                    }
                    // Reel while the line takes it; ease off when it runs.
                    let hold = if bot.lmb_down {
                        line.tension < 0.8
                    } else {
                        line.tension < 0.45
                    };
                    out.lmb = hold;
                }
                Phase::Ready if bot.line_was_out || bot.phase_s > 3.0 => {
                    // Landed, lost or never out: cast again.
                    bot.phase = 2;
                    bot.phase_s = 0.0;
                    bot.tries += 1;
                }
                Phase::Floating | Phase::Nibble if bot.phase_s > 35.0 => {
                    // Nothing biting here: wind in and try along the shore.
                    out.rmb_tap = true;
                    bot.phase = 2;
                    bot.phase_s = 0.0;
                    bot.tries += 1;
                    // Cast along the shore instead, at open water only: a
                    // turn from the first cast, one side then the other.
                    if let Some(Goal::Point(water, stand)) = bot.goal {
                        let first = *bot.fish_from.get_or_insert((water, stand));
                        let sides = [0.45_f32, -0.45, 0.9, -0.9, 0.0];
                        let k = bot.tries as usize % sides.len();
                        let turned = Quat::from_axis_angle(s.up, sides[k]) * (first.0 - first.1);
                        let at = first.1 + turned;
                        let open = (1..=3).all(|m| {
                            surface_height((first.1 + turned * (m as f32 / 3.0)).normalize()) < -0.6
                                || m == 1
                        });
                        let at = if open { at } else { first.0 };
                        bot.goal = Some(Goal::Point(at, first.1));
                    }
                }
                _ => bot.bite_s = 0.0,
            }
            if phase != Phase::Ready {
                bot.line_was_out = true;
            }
            // Twelve casts and nothing: the fish here are caught or shy; a
            // hundred metres along the shore, as a player moves on (seen
            // 2026-11-20: two caught, then forty casts and no bite). Past the
            // schools' 90 m despawn, so new ones (new kinds) spawn round the
            // new stand (2026-11-23: eight schools in the first minute, none
            // after in fifteen, the third kind never there).
            if bot.tries > 0
                && bot.tries.is_multiple_of(12)
                && phase == Phase::Ready
                && bot.injected.is_empty()
            {
                // A point along the shore computed from the cast had no route
                // over land (2026-11-23, "never reached the shore"): the walk
                // away over dry ground and the shore search a player uses.
                info!("showcase: no bite in twelve casts; a hundred metres off, then the shore");
                bot.injected.push_back(file::Act::Away(100.0));
                bot.injected.push_back(file::Act::Hand("rod".into()));
                bot.goal = None;
                bot.fish_from = None;
                bot.tries += 1;
                bot.phase = 0;
                bot.phase_s = 0.0;
                return Status::Running;
            }
            if bot.tries > 60 {
                return Status::Fail("sixty casts and no catch".into());
            }
        }
    }
    Status::Running
}

/// Till a small field with the shovel: a fresh cell ahead and its grassy
/// neighbours, F on each.
fn till(bot: &mut Bot, n: u32, s: &Sight, out: &mut Intent) -> Status {
    // The shovel back in hand when a walk on swapped it for the pickaxe
    // (2026-11-22: stone on the way to a cell, then "the shovel is not in
    // hand").
    if s.tools.held() != Some(Tool::Shovel) {
        if bot.fetch_tool(s, out, Some(Tool::Shovel)) {
            return Status::Running;
        }
        if !s.tools.tools().contains(&Tool::Shovel) {
            return Status::Fail("no shovel".into());
        }
        return Status::Running;
    }
    let tilled = s.tally.tilled - bot.mark.tilled;
    if tilled > bot.count {
        bot.count = tilled;
        if let Some(Goal::Cell(key)) = bot.goal {
            bot.field.push(key);
            bot.used.insert(key);
        }
        bot.goal = None;
    }
    if bot.count >= n {
        return Status::Done;
    }
    let Some(Goal::Cell(key)) = bot.goal else {
        // Next to the field so far, or ahead for the first. Never a cell a
        // standing tree holds: the game says "Cut down the tree first" and
        // tills nothing (owner, 2026-11-23: "do you get the logs where it
        // says cut down tree first?").
        let under_tree = |key: u32| {
            let records = s.fine.set.finest_records();
            s.fine
                .set
                .finest_index_of(key)
                .and_then(|i| pbd_core::column::layer_at(records[i].direction_height[3] - 0.5))
                .is_some_and(|layer| {
                    digging::under_standing_tree(s.fine, s.save, s.gather.0.axe_logs, (key, layer))
                })
        };
        let cells: Vec<_> = bot
            .fresh_cells(s, 1.8, 4.6)
            .into_iter()
            .filter(|c| !under_tree(c.0))
            .collect();
        let last = bot.field.last().copied();
        let anchor = last.and_then(|k| bot.top_of(s, k));
        let next = match anchor {
            Some(a) => cells
                .into_iter()
                .min_by(|x, y| x.1.distance(a).total_cmp(&y.1.distance(a)))
                .map(|c| c.0),
            None => bot
                .cell_ahead(s, 2.4, 4.0)
                .map(|c| c.0)
                .filter(|&k| !under_tree(k)),
        };
        match next {
            Some(key) => {
                bot.goal = Some(Goal::Cell(key));
                bot.phase_s = 0.0;
            }
            None => {
                bot.roam(s, out);
            }
        }
        return Status::Running;
    };
    let Some(top) = bot.top_of(s, key) else {
        bot.used.insert(key);
        bot.goal = None;
        return Status::Running;
    };
    let aimed = bot.aim_at(s, out, top - s.up * 0.25);
    let on = bot.aimed_cell(s).is_some_and(|(c, _)| c == key);
    if aimed && on && bot.phase_s > 0.35 && bot.tries < 2 {
        out.taps.push(KeyCode::KeyF);
        bot.tries += 1;
        bot.phase_s = 0.0;
    }
    if bot.phase_s > 2.0 {
        bot.used.insert(key);
        bot.goal = None;
        bot.tries = 0;
    }
    if bot.act_s > 180.0 {
        return Status::Fail(format!("tilled {} of {n}", bot.count));
    }
    Status::Running
}

/// Whether a cell's top, within a few layers of its generated ground, is
/// tilled soil with air over it.
fn bot_top_tilled(s: &Sight, key: u32) -> bool {
    let Some(r) = s
        .fine
        .set
        .finest_index_of(key)
        .map(|i| &s.fine.set.finest_records()[i])
    else {
        return false;
    };
    let Some(base) = pbd_core::column::layer_at(r.direction_height[3] - 0.5) else {
        return false;
    };
    (base.saturating_sub(4)..base + 4).any(|l| {
        digging::material_of(s.fine, s.save, (key, l)) == Some(Material::Tilled)
            && digging::material_of(s.fine, s.save, (key, l + 1)) == Some(Material::Air)
    })
}

/// Sow the field's tilled cells with the seed in hand.
/// A key by the name a showcase file gives it.
fn key_named(name: &str) -> Option<KeyCode> {
    Some(match name {
        "F" => KeyCode::KeyF,
        "W" => KeyCode::KeyW,
        "A" => KeyCode::KeyA,
        "S" => KeyCode::KeyS,
        "D" => KeyCode::KeyD,
        "E" => KeyCode::KeyE,
        "Q" => KeyCode::KeyQ,
        "Space" => KeyCode::Space,
        "Shift" => KeyCode::ShiftLeft,
        "O" => KeyCode::KeyO,
        "M" => KeyCode::KeyM,
        "Tab" => KeyCode::Tab,
        "Escape" => KeyCode::Escape,
        "Enter" => KeyCode::Enter,
        // Build mode and the yards' views (`vehicle-yards` design 8).
        "B" => KeyCode::KeyB,
        "Z" => KeyCode::KeyZ,
        "K" => KeyCode::KeyK,
        "G" => KeyCode::KeyG,
        "R" => KeyCode::KeyR,
        "Ctrl" => KeyCode::ControlLeft,
        "PageUp" => KeyCode::PageUp,
        "PageDown" => KeyCode::PageDown,
        "End" => KeyCode::End,
        "Minus" => KeyCode::Minus,
        "1" => KeyCode::Digit1,
        "2" => KeyCode::Digit2,
        "3" => KeyCode::Digit3,
        "4" => KeyCode::Digit4,
        "5" => KeyCode::Digit5,
        "6" => KeyCode::Digit6,
        "7" => KeyCode::Digit7,
        "8" => KeyCode::Digit8,
        "9" => KeyCode::Digit9,
        "0" => KeyCode::Digit0,
        _ => return None,
    })
}

/// The nearest place of a kind round the walker (`mission-playthrough`
/// design 5), a direction from the planet's centre: a town's middle, or the
/// first of 24 bearings on rings 40 m apart out to 4 km that is a reef or
/// dry ground of the climate asked.
fn seek_target(kind: &str, s: &Sight) -> Option<Vec3> {
    use pbd_core::farming::Climate;
    // The nearest town but the one the bot is in: walked twice, there and
    // back between a pair that are each other's nearest (`memory-leak`,
    // the town route; owner, 2026-11-25: "route between two towns").
    if kind == "other-town" {
        let near = super::missions::TOWN_NEAR_M / planet_radius();
        return s
            .towns
            .iter()
            .copied()
            .filter(|t| t.distance(s.up) > near)
            .min_by(|a, b| a.distance(s.up).total_cmp(&b.distance(s.up)));
    }
    if kind == "town" {
        return s
            .towns
            .iter()
            .copied()
            .min_by(|a, b| a.distance(s.up).total_cmp(&b.distance(s.up)));
    }
    let cfg = pbd_app::planet::terrain_config();
    let want = match kind {
        "hot" | "desert" => Some(Climate::Hot),
        "temperate" => Some(Climate::Temperate),
        "cold" => Some(Climate::Cold),
        _ => None,
    };
    let fits = |d: Vec3| match want {
        Some(climate) => {
            let h = surface_height(d);
            let biome = pbd_core::planet_gen::biome_at(cfg, d, h + 1.0);
            // A desert: hot and open, no trees to till round (2026-11-22:
            // jungle, hot too, gave ten minutes of "Cut down the tree first").
            h > 0.5
                && Climate::of(biome) == Some(climate)
                && (kind != "desert" || biome == pbd_core::planet_gen::Biome::Desert)
        }
        None => {
            pbd_core::ocean::places::environment(cfg, d) == Some(pbd_core::fauna::Environment::Reef)
        }
    };
    // A climate holds over the whole patch the field is dug in, not only at
    // the point (2026-11-22: the point was jungle, the field 6 m off
    // temperate, and every chili refused): the point and eight bearings at
    // 8 and 15 m.
    let patch = |d: Vec3| {
        if want.is_none() {
            return fits(d);
        }
        let e = d.any_orthonormal_vector();
        let n = d.cross(e);
        fits(d)
            && [8.0_f32, 15.0, 22.0, 30.0].iter().all(|&m| {
                let a = m / planet_radius();
                (0..8).all(|k| {
                    let b = k as f32 * std::f32::consts::TAU / 8.0;
                    fits((d * a.cos() + (e * b.cos() + n * b.sin()) * a.sin()).normalize())
                })
            })
    };
    if patch(s.up) {
        return Some(s.up);
    }
    if want.is_none() {
        return nearest_reef_rock(s.up);
    }
    let east = s.up.any_orthonormal_vector();
    let north = s.up.cross(east);
    for ring in 1..=100 {
        let angle = ring as f32 * 40.0 / planet_radius();
        for k in 0..24 {
            let bearing = k as f32 * std::f32::consts::TAU / 24.0;
            let d = (s.up * angle.cos()
                + (east * bearing.cos() + north * bearing.sin()) * angle.sin())
            .normalize();
            if patch(d) {
                return Some(d);
            }
        }
    }
    None
}

/// The nearest column whose top is reef rock, from `up`: rings every 20 m
/// out to the far side, a point every 20 m round each, nearest first
/// (2026-11-22: 24 bearings on 40 m rings out to 4 km were a kilometre apart
/// at the edge, and found "no reef within 4 km" on a world with reefs).
fn nearest_reef_rock(up: Vec3) -> Option<Vec3> {
    let cfg = pbd_app::planet::terrain_config();
    let is_rock = |d: Vec3| {
        let surface = pbd_core::planet_gen::surface_altitude(cfg, d).floor();
        pbd_core::ocean::cells::top(cfg, d, surface) == Some(Material::ReefRock)
    };
    if is_rock(up) {
        return Some(up);
    }
    let east = up.any_orthonormal_vector();
    let north = up.cross(east);
    // Every 2 m out to 40 m, then every 20 m (2026-11-22: rings every 20 m
    // from 20 m out missed a rock 2.7 m off and sent the dig 20 m away).
    let far = planet_radius() * std::f32::consts::PI;
    let radii = (1..=20)
        .map(|k| k as f32 * 2.0)
        .chain((3..).map(|k| k as f32 * 20.0).take_while(move |&m| m < far));
    for metres in radii {
        let angle = metres / planet_radius();
        let spacing = if metres <= 40.0 { 2.0 } else { 20.0 } / planet_radius();
        let round = ((std::f32::consts::TAU * angle.sin()) / spacing)
            .ceil()
            .max(6.0) as u32;
        for k in 0..round {
            let bearing = k as f32 * std::f32::consts::TAU / round as f32;
            let d = (up * angle.cos()
                + (east * bearing.cos() + north * bearing.sin()) * angle.sin())
            .normalize();
            if is_rock(d) {
                return Some(d);
            }
        }
    }
    None
}

/// The row of a layer's colour key a class names: the key's last word, or
/// its last part after an underscore (`reef` is `world_map.place.coral_reef`,
/// `desert` is `world_map.biome.desert`).
fn key_row(key: &[(&str, [u8; 3])], class: &str) -> Option<usize> {
    key.iter().position(|(name, _)| {
        let last = name.rsplit('.').next().unwrap_or(name);
        last == class || last.ends_with(&format!("_{class}"))
    })
}

/// The pixel of the base level whose class in a layer is `row` nearest
/// `up`, as a direction from the planet's centre: what the map draws in that
/// colour, read off the texels it drew it from (`mission-playthrough` 5.8).
fn nearest_of_class(
    texels: &[pbd_core::map::Texel],
    class: fn(&pbd_core::map::Texel) -> Option<usize>,
    row: usize,
    up: Vec3,
) -> Option<Vec3> {
    let (width, height) = pbd_app::world_map::level_size(pbd_app::world_map::BASE);
    if texels.len() != width * height {
        return None;
    }
    texels
        .iter()
        .enumerate()
        .filter(|(_, t)| class(t) == Some(row))
        .map(|(i, _)| pbd_core::geo::pixel_direction(i % width, i / width, width, height))
        .min_by(|a, b| a.distance(up).total_cmp(&b.distance(up)))
}

/// The `MapGoal` act (`mission-playthrough` 5.8): plan a far goal from the
/// map, as a player does. Open it with M, pick the layer by its legend row,
/// find the pixel of the class nearest the player, zoom out until it is near
/// the middle of the screen, put the pointer on it and zoom in, look again
/// at the finer level's pixels round it, right-click a mark there and close
/// the map. A reef the map shows none of falls back on the generator's
/// search for reef rock, marked the same way.
fn map_goal(bot: &mut Bot, layer: &str, class: &str, s: &Sight, out: &mut Intent) -> Status {
    use super::map_screen::MapOverlay;
    let name = format!("map.layer.{layer}");
    let Some(index) = s.map_layers.iter().position(|l| l.name == name) else {
        return Status::Fail(format!("no map layer {layer}"));
    };
    let raster = s.map_layers[index];
    let Some(row) = key_row(raster.key, class) else {
        return Status::Fail(format!("no {class} on the map's {layer} layer"));
    };
    if bot.phase == 0 {
        if s.screen != Screen::Map {
            out.taps.push(KeyCode::KeyM);
        }
        bot.next_phase();
        return Status::Running;
    }
    if bot.phase_s < 0.2 {
        return Status::Running;
    }
    if s.screen != Screen::Map && bot.phase < 10 {
        if bot.phase == 1 && bot.phase_s < 3.0 {
            return Status::Running;
        }
        return Status::Fail("the map is not up".into());
    }
    let (Some(view), Some(size)) = (s.map_view, s.window) else {
        return Status::Fail("the map is not up".into());
    };
    let view = view.clamped(size);
    let on_screen = |goal: Vec3| view.to_screen(pbd_core::geo::project(goal), size);
    match bot.phase {
        // The layer's row in the legend, pointed at and clicked.
        1 if bot.phase_s > 0.8 => {
            if s.map_overlay == Some(MapOverlay::Layer(index)) {
                bot.phase = 3;
                bot.phase_s = 0.0;
                return Status::Running;
            }
            let Some(&(_, at)) = s.legend.iter().find(|(k, _)| *k == index) else {
                return Status::Fail(format!("no legend row for the {layer} layer"));
            };
            out.pointer = Some(at);
            bot.next_phase();
        }
        2 if bot.phase_s > 0.3 => {
            out.click = Some(Click::MapLayer(index));
            bot.next_phase();
        }
        // The nearest pixel of the class.
        3 if bot.phase_s > 0.6 => {
            if s.map_overlay != Some(MapOverlay::Layer(index)) {
                if bot.phase_s > 4.0 {
                    return Status::Fail(format!("the legend did not pick the {layer} layer"));
                }
                return Status::Running;
            }
            let found = match &s.map_texels {
                Some(texels) => nearest_of_class(texels, raster.class, row, s.up),
                // The base is still being built or read: a while for it.
                None if bot.phase_s < 30.0 => return Status::Running,
                None => None,
            };
            let goal = match found {
                Some(d) => {
                    info!(
                        "showcase: map goal {layer}/{class}: the nearest on the map {:.0} m off",
                        d.distance(s.up) * planet_radius()
                    );
                    d
                }
                None if class == "reef" => {
                    let Some(d) = nearest_reef_rock(s.up) else {
                        return Status::Fail("no reef on the map, and no reef rock found".into());
                    };
                    info!(
                        "showcase: map goal {layer}/{class}: none on the map; the reef rock search found one {:.0} m off",
                        d.distance(s.up) * planet_radius()
                    );
                    d
                }
                None => return Status::Fail(format!("no {class} on the map")),
            };
            bot.mark_goal = Some(goal);
            bot.map_zoom = (0.0, 0);
            bot.next_phase();
        }
        // Zoom out about the middle until the goal is near it, clear of the
        // legend at the side, or the whole planet is on screen.
        4 => {
            let Some(goal) = bot.mark_goal else {
                return Status::Fail("lost the map goal".into());
            };
            let at = on_screen(goal);
            let middle = size / 2.0;
            let near = ((at - middle).abs() - size * 0.3).max_element() <= 0.0;
            let widest = bot.map_zoom.1 > 0 && view.px_per_turn >= bot.map_zoom.0 - 0.5;
            if near || widest || bot.map_zoom.1 >= 30 {
                out.pointer = Some(at);
                bot.map_zoom = (0.0, 0);
                bot.next_phase();
            } else {
                out.pointer = Some(middle);
                out.wheel = 1;
                bot.map_zoom = (view.px_per_turn, bot.map_zoom.1 + 1);
                bot.phase_s = 0.0;
            }
        }
        // Zoom in about the goal until the finest level's pixel is a screen
        // pixel, to see it before marking it.
        5 => {
            let Some(goal) = bot.mark_goal else {
                return Status::Fail("lost the map goal".into());
            };
            out.pointer = Some(on_screen(goal));
            let finest = pbd_app::world_map::LEVELS[pbd_app::world_map::LEVELS.len() - 1] as f32;
            let stopped = bot.map_zoom.1 > 0 && view.px_per_turn <= bot.map_zoom.0 + 0.5;
            if view.px_per_turn >= finest || stopped || bot.map_zoom.1 >= 30 {
                bot.next_phase();
            } else if bot.phase_s > 0.15 {
                out.wheel = -1;
                bot.map_zoom = (view.px_per_turn, bot.map_zoom.1 + 1);
                bot.phase_s = 0.0;
            }
        }
        // Look again at the level drawn now: the pixel of the class nearest
        // the goal, within six of it.
        6 if bot.phase_s > 0.3 => {
            let Some(goal) = bot.mark_goal else {
                return Status::Fail("lost the map goal".into());
            };
            let level = view.level();
            let (width, height) = pbd_app::world_map::level_size(level);
            let uv = pbd_core::geo::project(goal);
            let col = (uv.x * width as f32).floor() as i64;
            let line = (uv.y * height as f32).floor() as i64;
            let cfg = pbd_app::planet::terrain_config();
            let mut best: Option<Vec3> = None;
            for dy in -6..=6_i64 {
                for dx in -6..=6_i64 {
                    let x = (col + dx).rem_euclid(width as i64) as usize;
                    let y = (line + dy).clamp(0, height as i64 - 1) as usize;
                    let texel = pbd_app::world_map::pixel_texel(cfg, level, x, y);
                    if (raster.class)(&texel) != Some(row) {
                        continue;
                    }
                    let d = pbd_core::geo::pixel_direction(x, y, width, height);
                    if best.is_none_or(|b| d.distance(goal) < b.distance(goal)) {
                        best = Some(d);
                    }
                }
            }
            match best {
                Some(d) => {
                    info!(
                        "showcase: map goal {layer}/{class}: seen at {:.1} m a pixel, {:.0} m off",
                        view.metres_per_pixel(),
                        d.distance(s.up) * planet_radius()
                    );
                    bot.mark_goal = Some(d);
                }
                None => info!(
                    "showcase: map goal {layer}/{class}: not seen at {:.1} m a pixel; marked where the base showed it",
                    view.metres_per_pixel()
                ),
            }
            out.pointer = bot.mark_goal.map(on_screen);
            bot.next_phase();
        }
        7 if bot.phase_s > 0.3 => {
            out.pointer = bot.mark_goal.map(on_screen);
            out.rmb_tap = true;
            bot.next_phase();
        }
        8 if bot.phase_s > 1.0 => {
            let set = super::map_screen::marks_of(s.save)
                .last()
                .zip(bot.mark_goal)
                .is_some_and(|(m, goal)| m.direction().distance(goal.normalize()) < 0.01);
            if !set {
                // A pin already there: the click took it away; once more
                // puts it back as the newest.
                if bot.tries < 2 {
                    bot.tries += 1;
                    bot.phase = 7;
                    bot.phase_s = 0.0;
                    return Status::Running;
                }
                return Status::Fail("the right click set no waypoint".into());
            }
            if let Some(goal) = bot.mark_goal {
                info!(
                    "showcase: map goal {layer}/{class}: marked, {:.0} m off",
                    goal.distance(s.up) * planet_radius()
                );
            }
            if bot.stilled.insert("map goal") {
                bot.want_still = true;
            }
            bot.next_phase();
        }
        9 if bot.phase_s > 0.6 => {
            out.taps.push(KeyCode::KeyM);
            bot.next_phase();
        }
        10 if bot.phase_s > 0.4 && s.screen != Screen::Map => return Status::Done,
        10 if bot.phase_s > 3.0 => {
            bot.phase = 9;
            bot.phase_s = 0.0;
        }
        _ => {}
    }
    Status::Running
}

/// Along the ground from the feet toward `d`, every 3 m out to `reach`: the
/// last dry point before the sea, on the ground, and how far off the sea
/// starts (`None` when it does not within `reach`).
fn toward_coast(s: &Sight, d: Vec3, reach: f32) -> (Option<Vec3>, Option<f32>) {
    let side = tangent(d - s.up, s.up).normalize_or_zero();
    let mut dry = None;
    let mut m = 3.0;
    while m <= reach {
        let a = m / planet_radius();
        let p = (s.up * a.cos() + side * a.sin()).normalize();
        let h = surface_height(p);
        if h < 0.0 {
            return (dry, Some(m));
        }
        dry = Some(p * (planet_radius() + h));
        m += 3.0;
    }
    (dry, None)
}

/// The `ToMark` act: walk to the newest waypoint in legs of 120 m (5.6). A
/// mark at sea is walked to as far as the coast on the way, where the
/// walk ends with the water a few metres ahead, for a `Swim` (5.7 leg 1).
fn to_mark(bot: &mut Bot, mark: pbd_core::map::Mark, s: &Sight, out: &mut Intent) -> Status {
    let d = mark.direction();
    if mark.reached_far(s.feet, planet_radius()) {
        return Status::Done;
    }
    let off = d.distance(s.up) * planet_radius();
    if (bot.act_s % 10.0) < s.dt {
        info!("showcase: to the mark: {off:.0} m off");
    }
    if surface_height(d) >= 0.0 {
        let leg = leg_toward(s, d, 120.0);
        let there = bot.walk_to(s, out, leg, pbd_core::map::MARK_NEAR_M * 0.5) == Walked::There;
        return if there && off < 120.0 {
            Status::Done
        } else {
            Status::Running
        };
    }
    if feet_wet(s) || surface_height(s.up) < -0.3 {
        info!("showcase: to the mark: in the water at the coast, {off:.0} m from the mark at sea");
        return Status::Done;
    }
    let (dry, sea) = toward_coast(s, d, off.min(120.0));
    if sea.is_some_and(|m| m <= 4.0) {
        info!("showcase: to the mark: at the coast, {off:.0} m from the mark at sea");
        return Status::Done;
    }
    let leg = match (dry, sea) {
        // The sea within the leg: the last dry ground before it.
        (Some(dry), Some(_)) => dry,
        _ => leg_toward(s, d, 120.0),
    };
    let _ = bot.walk_to(s, out, leg, 1.5);
    Status::Running
}

/// A `Swim` under way: the place swum to (a direction from the planet's
/// centre), the nearest it has come and when, the 30 degree turns made for
/// want of headway, and the last distance logged.
#[derive(Clone, Copy, Debug)]
struct SwimRun {
    target: Vec3,
    best: f32,
    since: f32,
    turns: u32,
    logged: f32,
}

/// The `Swim` act (`mission-playthrough` 5.7, legs 2 to 4): from the coast
/// straight into the water, with no planner; across on the surface, Space
/// held a beat in every second to keep the head up, steering on the bearing
/// to the place, 30 degrees turned when 30 s bring it no nearer (a failure
/// after three turns, logged with the position); within 6 m Space let go to
/// sink, looking down about 60 degrees for the `Dig` after it.
fn swim(bot: &mut Bot, kind: &str, s: &Sight, out: &mut Intent) -> Status {
    if bot.phase == 0 {
        let mark = super::map_screen::marks_of(s.save)
            .last()
            .map(|m| m.direction());
        let target = match kind {
            "reef" => nearest_reef_rock(mark.unwrap_or(s.up)),
            "mark" => mark,
            _ => return Status::Fail(format!("no swim kind {kind}")),
        };
        let Some(target) = target else {
            return Status::Fail(format!("no {kind} to swim to"));
        };
        let off = target.distance(s.up) * planet_radius();
        if off > 2000.0 {
            return Status::Fail(format!("the {kind} is {off:.0} m off, too far to swim"));
        }
        info!("showcase: swim {kind}: {off:.0} m off; into the water");
        bot.swim = Some(SwimRun {
            target,
            best: off,
            since: s.now,
            turns: 0,
            logged: s.now,
        });
        bot.next_phase();
        return Status::Running;
    }
    let Some(mut run) = bot.swim else {
        return Status::Fail("lost the swim".into());
    };
    let at = run.target * (planet_radius() + surface_height(run.target));
    let off = run.target.distance(s.up) * planet_radius();
    let toward = tangent(at - s.feet, s.up);
    let altitude = s.feet.length() - planet_radius();
    let in_water = feet_wet(s) || (surface_height(s.up) < -0.3 && altitude < 0.5);
    let status = if bot.phase == 1 {
        if off < 6.0 {
            info!("showcase: swim {kind}: over it, {off:.1} m off; letting go of Space to sink");
            bot.next_phase();
            Status::Running
        } else {
            if off < run.best - 1.0 {
                run.best = off;
                run.since = s.now;
            } else if s.now - run.since > 30.0 {
                run.turns += 1;
                if run.turns > 3 {
                    let pbd_app::place::Place { lat, lon, .. } = pbd_app::place::Place::of(s.up);
                    return Status::Fail(format!(
                        "swim {kind}: no nearer in 30 s after three turns, {off:.0} m off at lat {lat:.4}, lon {lon:.4}, {altitude:.1} m"
                    ));
                }
                info!(
                    "showcase: swim {kind}: no nearer in 30 s ({off:.0} m off); turning 30 degrees ({} of 3)",
                    run.turns
                );
                run.best = off;
                run.since = s.now;
            }
            let heading =
                Quat::from_axis_angle(s.up, -(run.turns as f32 * 30.0_f32.to_radians())) * toward;
            out.held.insert(KeyCode::KeyW);
            if in_water {
                if (bot.act_s % 1.0) < 0.35 {
                    out.held.insert(KeyCode::Space);
                }
                bot.steer(s, out, heading, 0.0);
            } else {
                // On land, at the start off the beach or on an island or a
                // spit the line to the reef crosses (2026-11-22: stalled
                // 604 m off on a shore at 1.9 m): walked by the planner in
                // short legs toward the place, as any walk on land is; where
                // the leg ends at the water the walk goes straight on in.
                out.held.remove(&KeyCode::KeyW);
                let leg = leg_toward(s, run.target, 40.0);
                let _ = bot.walk_to(s, out, leg, 2.0);
            }
            if s.now - run.logged >= 4.0 {
                run.logged = s.now;
                info!(
                    "showcase: swim {kind}: {off:.0} m off, {}",
                    if in_water { "swimming" } else { "wading in" }
                );
            }
            Status::Running
        }
    } else {
        // Down to it: no Space, so the swimmer sinks; on toward it while it
        // is more than 3 m off, looking down at it.
        if off > 3.0 {
            out.held.insert(KeyCode::KeyW);
        }
        let aimed = bot.steer(s, out, toward, -60.0_f32.to_radians());
        if (aimed && bot.phase_s > 3.0) || bot.phase_s > 6.0 {
            info!("showcase: swim {kind}: down at it, {off:.1} m off, {altitude:.1} m");
            Status::Done
        } else {
            Status::Running
        }
    };
    bot.swim = Some(run);
    status
}

/// The point at most `max_m` along the ground toward `d` (a direction from
/// the planet's centre), on the ground there: a long seek walks in legs over
/// loaded ground (2026-11-22: a reef 2645 m off, the planners asked every
/// frame for a goal whose cell was not loaded, the game at three and a half
/// cores and the owner's "game is lagging").
fn leg_toward(s: &Sight, d: Vec3, max_m: f32) -> Vec3 {
    let off = d.distance(s.up) * planet_radius();
    let dir = if off <= max_m {
        d
    } else {
        let side = tangent(d - s.up, s.up).normalize_or_zero();
        let a = max_m / planet_radius();
        (s.up * a.cos() + side * a.sin()).normalize()
    };
    dir * (planet_radius() + surface_height(dir).max(0.0))
}

/// Go to the nearest place of a kind (`Act::Seek`).
fn seek(bot: &mut Bot, kind: &str, s: &Sight, out: &mut Intent) -> Status {
    if !matches!(
        kind,
        "hot" | "desert" | "temperate" | "cold" | "reef" | "town" | "other-town"
    ) {
        return Status::Fail(format!("no place kind {kind}"));
    }
    if bot.phase == 0 {
        let Some(d) = seek_target(kind, s) else {
            return Status::Fail(format!("no {kind} found"));
        };
        let at = d * (planet_radius() + surface_height(d).max(0.0));
        info!(
            "showcase: seek {kind}: {:.0} m off",
            d.distance(s.up) * planet_radius()
        );
        bot.goal = Some(Goal::Point(at, at));
        bot.next_phase();
        return Status::Running;
    }
    let Some(Goal::Point(at, _)) = bot.goal else {
        return Status::Fail("lost the place sought".into());
    };
    let d = at.normalize_or(s.up);
    let off = d.distance(s.up) * planet_radius();
    match kind {
        "town" | "other-town" => {
            let leg = leg_toward(s, d, 120.0);
            if off < super::missions::TOWN_NEAR_M * 0.5
                || (bot.walk_to(s, out, leg, super::missions::TOWN_NEAR_M * 0.5) == Walked::There
                    && off < 120.0)
            {
                return Status::Done;
            }
        }
        "reef" => {
            let cfg = pbd_app::planet::terrain_config();
            let altitude = s.feet.length() - planet_radius();
            let in_sea = surface_height(s.up) < -1.0 && altitude < 0.5;
            let on_reef = pbd_core::ocean::places::environment(cfg, s.up)
                == Some(pbd_core::fauna::Environment::Reef);
            // At the reef rock sought, not the first reef water swum onto.
            if on_reef && off < 6.0 && altitude < -0.3 {
                // Over it a moment, for the count.
                if bot.phase_s > 1.0 && bot.phase >= 2 {
                    return Status::Done;
                }
                if bot.phase < 2 {
                    bot.next_phase();
                }
                return Status::Running;
            }
            if in_sea {
                // Swimming: on toward it, as a player swims.
                out.held.insert(KeyCode::KeyW);
                bot.steer(s, out, tangent(at - s.feet, s.up), 0.0);
                if (bot.phase_s % 4.0) < s.dt {
                    info!("showcase: seek reef: swimming, {off:.0} m off");
                }
            } else {
                let _ = bot.walk_to(s, out, leg_toward(s, d, 120.0), 1.0);
            }
        }
        _ => {
            let leg = leg_toward(s, d, 120.0);
            if off < 3.0 || (bot.walk_to(s, out, leg, 3.0) == Walked::There && off < 120.0) {
                // Home from here: the field is dug near home, and home was
                // the run's start, 40 m back on temperate ground (2026-11-22,
                // every chili refused).
                bot.home = Some(at);
                bot.climate = match kind {
                    "hot" | "desert" => Some(pbd_core::farming::Climate::Hot),
                    "temperate" => Some(pbd_core::farming::Climate::Temperate),
                    "cold" => Some(pbd_core::farming::Climate::Cold),
                    _ => None,
                };
                // MEASUREMENT: the game's own climate under the feet, beside
                // the seek's.
                let cell = s.contact.finest_key(s.up);
                let layer = pbd_core::column::layer_at(s.feet.length() - planet_radius() - 0.5);
                let h = surface_height(s.up);
                info!(
                    "showcase: seek {kind}: there; the game's climate {:?} (cell {cell:?}, layer {layer:?}), the generated surface {h:.1} m, biome there {:?}, at the layer {:?}",
                    cell.zip(layer)
                        .and_then(|(c, l)| super::farm::climate_at(s.fine, c, l)),
                    pbd_core::planet_gen::biome_at(
                        pbd_app::planet::terrain_config(),
                        s.up,
                        h + 1.0
                    ),
                    layer.map(|l| pbd_core::planet_gen::biome_at(
                        pbd_app::planet::terrain_config(),
                        s.up,
                        pbd_core::column::layer_altitude(l) + 1.0
                    )),
                );
                return Status::Done;
            }
        }
    }
    Status::Running
}

fn plant(bot: &mut Bot, n: u32, s: &Sight, out: &mut Intent) -> Status {
    if bot.phase == 0 {
        // Wheat when there is any: the field's bread comes from it.
        // A seed already in hand is the one sown (`mission-playthrough`
        // design 5: turnip and kale after a `Select`).
        let in_hand = s
            .slots
            .held()
            .map(|st| st.item)
            .filter(|&item| wanted("seed", item));
        let seed = if in_hand.is_some() {
            ""
        } else if carried(s.slots, "wheat-seed") >= n {
            "wheat-seed"
        } else {
            "seed"
        };
        if seed.is_empty() {
            bot.next_phase();
            return Status::Running;
        }
        match bot.select(s, out, &|item| wanted(seed, item)) {
            Status::Done => bot.next_phase(),
            Status::Fail(why) => return Status::Fail(format!("seed: {why}")),
            Status::Running => {}
        }
        return Status::Running;
    }
    let planted = s.tally.planted - bot.mark.planted;
    if planted > bot.count {
        bot.count = planted;
        bot.tries = 0;
        bot.phase_s = 0.0;
    }
    if bot.count >= n {
        return Status::Done;
    }
    // The field's cells open to a seed now, by the game's own rules: tilled
    // soil under air with nothing growing (2026-11-22: a second sowing went
    // round cells the first had planted, "Something is already growing
    // here", and cells never tilled, "Seeds need tilled soil", 84 times).
    // Round them for one it could not see or reach.
    let open: Vec<u32> = bot
        .field
        .iter()
        .copied()
        .filter(|&k| super::farm::live_crop(s.fine, s.save, k).is_none() && bot_top_tilled(s, k))
        .collect();
    if open.is_empty() {
        return Status::Fail(format!("planted {} of {n}: no tilled cell left", bot.count));
    }
    let key = open[(bot.tries as usize / 3) % open.len()];
    let Some(top) = bot.top_of(s, key) else {
        bot.tries += 3;
        return Status::Running;
    };
    let off = tangent(top - s.feet, s.up).length();
    if off > 3.6 {
        bot.walk_to(s, out, top, 2.6);
        bot.phase_s = 0.0;
        return Status::Running;
    }
    if off < 2.2 {
        // On it or at its edge, where the body is in the cell the seed
        // goes in: a step back.
        out.held.insert(KeyCode::KeyS);
    }
    bot.aim_at(s, out, top - s.up * 0.2);
    let on = bot.aimed_cell(s).is_some_and(|(c, _)| c == key);
    if on && off >= 2.0 && bot.phase_s > 0.5 {
        out.rmb_tap = true;
        bot.tries += 1;
        bot.phase_s = 0.0;
        // MEASUREMENT (`mission-playthrough` 5.3): the game's climate of
        // the cell sown, and how far it is from home.
        if let Some((c, l)) = bot.aimed_cell(s) {
            info!(
                "showcase: plant: sowing cell {c} layer {l}, the game's climate {:?}, {:.0} m from home, {:.0} m from the feet",
                super::farm::climate_at(s.fine, c, l),
                bot.home
                    .map_or(-1.0, |h| h.normalize().distance(top.normalize())
                        * planet_radius()),
                off,
            );
        }
    } else if bot.phase_s > 4.0 {
        // Out of sight from here: the next cell.
        bot.tries += 3;
        bot.phase_s = 0.0;
    }
    // Five minutes, the seed's fetch from the pack in them (2026-11-22: the
    // kale seed came to hand ten seconds before a two-minute limit).
    if bot.act_s > 300.0 {
        return Status::Fail(format!("planted {} of {n}", bot.count));
    }
    Status::Running
}

/// Pick wild plants: walk to each, F.
fn pick(bot: &mut Bot, n: u32, s: &Sight, out: &mut Intent) -> Status {
    let picked = s.tally.picked - bot.mark.picked;
    if picked / 2 > bot.count {
        bot.count = picked / 2;
        if let Some(Goal::Cell(key)) = bot.goal {
            bot.used.insert(key);
        }
        bot.goal = None;
    }
    if bot.count >= n {
        return Status::Done;
    }
    let Some(Goal::Cell(key)) = bot.goal else {
        let toward = s.feet.normalize_or(Vec3::Y);
        let cos = (70.0 / planet_radius()).cos();
        let mut best: Option<(u32, f32)> = None;
        for r in s.fine.set.finest_records() {
            let d = Vec3::from_slice(&r.direction_height[..3]);
            let Some(d) = d.try_normalize() else { continue };
            if d.dot(toward) < cos || bot.gave_up.contains(&r.key()) {
                continue;
            }
            let Some(layer) = pbd_core::column::layer_at(r.direction_height[3] - 0.5) else {
                continue;
            };
            if super::farm::wild_at(
                s.fine,
                s.save,
                s.farm,
                r.key(),
                layer,
                s.day * f64::from(pbd_core::daylight::DAY_S),
            )
            .is_none()
                || digging::under_standing_tree(
                    s.fine,
                    s.save,
                    s.gather.0.axe_logs,
                    (r.key(), layer),
                )
            {
                continue;
            }
            let dist = d.distance(toward) * planet_radius();
            if best.is_none_or(|b| dist < b.1) {
                best = Some((r.key(), dist));
            }
        }
        let Some((key, _)) = best else {
            return Status::Fail("no wild plant within 70 m".into());
        };
        bot.goal = Some(Goal::Cell(key));
        bot.phase = 0;
        bot.phase_s = 0.0;
        bot.tries = 0;
        return Status::Running;
    };
    let Some(top) = bot.top_of(s, key) else {
        bot.gave_up.insert(key);
        bot.goal = None;
        return Status::Running;
    };
    // Three presses of F that picked nothing: F offers nothing there (the
    // prompt is the player's tell), so try another plant.
    if bot.tries >= 3 && bot.phase_s > 0.5 {
        info!("showcase: F picks nothing on cell {key}; another plant");
        bot.gave_up.insert(key);
        bot.goal = None;
        return Status::Running;
    }
    match bot.phase {
        0 => match bot.walk_to(s, out, top, 2.2) {
            Walked::There => bot.next_phase(),
            _ if bot.phase_s > 40.0 => {
                bot.gave_up.insert(key);
                bot.goal = None;
            }
            _ => {}
        },
        _ => {
            let aimed = bot.aim_at(s, out, top - s.up * 0.25);
            let on = bot.aimed_cell(s).is_some_and(|(c, _)| c == key);
            if aimed && on && bot.phase_s > 0.4 {
                out.taps.push(KeyCode::KeyF);
                bot.phase_s = -1.0;
                bot.tries += 1;
            }
            if bot.phase_s > 3.0 {
                bot.gave_up.insert(key);
                bot.goal = None;
            }
        }
    }
    Status::Running
}

/// `PickUp` (`gather-by-hand`): walk to the nearest stone, or bush, shrub or
/// fern, that gives what `until` wants, look at it and press F, until.
fn pick_up(bot: &mut Bot, until: &Until, s: &Sight, out: &mut Intent) -> Status {
    use pbd_core::scatter::Kind;
    let gathered = s.tally.gathered - bot.mark.gathered;
    if gathered > bot.count {
        bot.count = gathered;
        bot.clutter_goal = None;
        bot.phase = 0;
        bot.tries = 0;
    }
    if bot.until_met(s, until) {
        return Status::Done;
    }
    let Some(odds) = s.odds else {
        return Status::Fail("no clutter odds".into());
    };
    let wants = |kind: Kind| match until {
        Until::Have(name, _) => kind.gives().0 == name,
        _ => true,
    };
    let Some((key, kind, centre)) = bot.clutter_goal else {
        let toward = s.feet.normalize_or(Vec3::Y);
        let cos = (80.0 / planet_radius()).cos();
        let mut best: Option<((u32, Kind, Vec3), f32)> = None;
        for r in s.fine.set.finest_records() {
            let Some(d) = Vec3::from_slice(&r.direction_height[..3]).try_normalize() else {
                continue;
            };
            if d.dot(toward) < cos || r.direction_height[3] < 0.3 {
                continue;
            }
            let taken = pbd_app::clutter::taken_at(s.save, r.key());
            for piece in pbd_app::clutter::pieces_of(r, &odds) {
                if !wants(piece.kind)
                    || taken.gone(piece.kind, s.day)
                    || bot.clutter_gave_up.contains(&(r.key(), piece.kind))
                {
                    continue;
                }
                let dist = piece.seat.distance(s.feet);
                if best.is_none_or(|b| dist < b.1) {
                    best = Some(((r.key(), piece.kind, piece.centre), dist));
                }
            }
        }
        let Some((goal, _)) = best else {
            return Status::Fail("no stone or shrub within 80 m".into());
        };
        bot.clutter_goal = Some(goal);
        bot.phase = 0;
        bot.phase_s = 0.0;
        bot.tries = 0;
        return Status::Running;
    };
    let give_up = |bot: &mut Bot| {
        bot.clutter_gave_up.insert((key, kind));
        bot.clutter_goal = None;
        bot.phase = 0;
        bot.tries = 0;
    };
    match bot.phase {
        0 => match bot.walk_to(s, out, centre, 1.4) {
            Walked::There => bot.next_phase(),
            _ if bot.phase_s > 40.0 => give_up(bot),
            _ => {}
        },
        // A tool in hand (the walk's own digging took the shovel up): F
        // with it tills or digs, so the bare hand first (run 9: the straw's
        // fibre was tilled at, never taken).
        _ if s.tools.held().is_some() && bot.injected.is_empty() => {
            bot.injected.push_back(file::Act::Hand("hand".into()));
        }
        _ => {
            let aimed = bot.aim_at(s, out, centre);
            // A piece that three presses of F do not take (out of reach,
            // or already gone) is left for the next.
            if aimed && bot.phase_s > 0.4 && bot.tries < 3 {
                out.taps.push(KeyCode::KeyF);
                bot.tries += 1;
                bot.phase_s = -1.0;
            }
            if bot.phase_s > 3.0 || (bot.tries >= 3 && bot.phase_s > 1.0) {
                give_up(bot);
            }
        }
    }
    Status::Running
}

/// Harvest the field: F on each of its cells.
fn harvest(bot: &mut Bot, n: u32, s: &Sight, out: &mut Intent) -> Status {
    // No field in mind (a run resumed after the sowing): the crops planted
    // within 150 m, as a player goes back to their field.
    if bot.field.is_empty() {
        let toward = s.feet.normalize_or(Vec3::Y);
        let cos = (150.0 / planet_radius()).cos();
        bot.field = s
            .fine
            .set
            .finest_records()
            .iter()
            .filter(|r| {
                Vec3::from_slice(&r.direction_height[..3])
                    .try_normalize()
                    .is_some_and(|d| d.dot(toward) >= cos)
            })
            .map(|r| r.key())
            .filter(|&k| super::farm::live_crop(s.fine, s.save, k).is_some())
            .collect();
        info!(
            "showcase: {} planted cells found to harvest",
            bot.field.len()
        );
    }
    let got = (s.tally.harvested - bot.mark.harvested) / 2;
    if got > bot.count {
        bot.count = got;
        bot.tries = 0;
    }
    if bot.count >= n {
        return Status::Done;
    }
    let at = bot.count as usize + bot.tries as usize / 2;
    let Some(&key) = bot.field.get(at) else {
        return Status::Fail(format!("harvested {} of {n}", bot.count));
    };
    let Some(top) = bot.top_of(s, key) else {
        bot.tries += 2;
        return Status::Running;
    };
    if tangent(top - s.feet, s.up).length() > 2.6 {
        if bot.walk_to(s, out, top, 2.2) == Walked::Stuck {
            bot.tries += 2;
        }
        bot.phase_s = 0.0;
        return Status::Running;
    }
    bot.aim_at(s, out, top - s.up * 0.2);
    let on = bot.aimed_cell(s).is_some_and(|(c, _)| c == key);
    if on && bot.phase_s > 0.6 {
        out.taps.push(KeyCode::KeyF);
        bot.tries += 1;
        bot.phase_s = 0.0;
    } else if bot.phase_s > 4.0 {
        // Out of sight from here: the next cell.
        bot.tries += 2;
        bot.phase_s = 0.0;
    }
    if bot.act_s > 90.0 {
        return Status::Fail(format!("harvested {} of {n}", bot.count));
    }
    Status::Running
}

/// The animals in view of a species (`any` for every one).
fn animals<'a>(
    s: &'a Sight,
    species: &'a str,
) -> impl Iterator<
    Item = (
        pbd_app::husbandry::Seen,
        &'a pbd_core::husbandry::LandSpecies,
    ),
> + 'a {
    s.yard
        .into_iter()
        .flat_map(|y| y.seen(s.origin))
        .filter_map(move |a| {
            let sp = s.land.get(a.species as usize)?;
            (species == "any" || sp.id == species).then_some((a, sp))
        })
}

/// The nearest herd of `species` within 1.2 km whose centre is on dry
/// grass, from the grid the game places wild herds by: its centre on the
/// ground, in the planet-centred frame the feet are in.
fn nearest_herd(s: &Sight, species: &str) -> Option<Vec3> {
    use pbd_core::husbandry::herds;
    let up = s.feet.normalize_or(s.up);
    let seed = pbd_app::planet::terrain_config().seed;
    let config = pbd_app::planet::terrain_config();
    herds::squares_near(up, 1200.0, planet_radius(), s.herds)
        .into_iter()
        .flat_map(|sq| herds::herds_in(seed, sq, planet_radius(), s.herds, s.land))
        .filter(|h| {
            s.land
                .get(h.species as usize)
                .is_some_and(|sp| sp.id == species)
        })
        .filter(|h| {
            pbd_app::planet::surface_height(h.centre) > 0.5
                && matches!(
                    pbd_core::planet_gen::top_material(
                        config,
                        h.centre,
                        pbd_core::planet_gen::surface_altitude(config, h.centre)
                    ),
                    Material::Grass | Material::DryGrass
                )
        })
        .map(|h| h.centre * (planet_radius() + pbd_app::planet::surface_height(h.centre)))
        .min_by(|a, b| a.distance(s.feet).total_cmp(&b.distance(s.feet)))
}

/// Tame: find a wild animal the carried food suits, food in hand, come near
/// and stand still, and feed it when it comes, until it trusts.
/// The tame act's phase while no animal it wants is in sight.
const LOST: u32 = 99;

/// Whether a mission is done, in the starter tree or the town tree.
fn mission_done(s: &Sight, id: &str) -> bool {
    s.missions.progress.is_done(id) || s.town.is_some_and(|t| t.is_done(id))
}

/// Talk to `n` townsfolk, each one not talked to before (`mission-playthrough`
/// design 6, "meet"): the nearest, walked up to and looked at, then F; the
/// talk shut with F, as the player shuts it.
fn talk(bot: &mut Bot, n: u32, s: &Sight, out: &mut Intent) -> Status {
    if matches!(s.screen, Screen::Talk | Screen::Trade | Screen::Board) {
        if let Some(who) = bot.talking_to.take()
            && bot.talked.insert(who)
        {
            bot.count += 1;
            info!(
                "showcase: talked to {}:{} ({} of {n})",
                who.0, who.1, bot.count
            );
        }
        if bot.phase_s > 1.5 {
            out.taps.push(KeyCode::KeyF);
            bot.phase_s = 0.0;
        }
        return Status::Running;
    }
    if bot.count >= n {
        return Status::Done;
    }
    let target = s
        .talkers
        .iter()
        .filter(|(site, index, _)| !bot.talked.contains(&(*site, *index)))
        .min_by(|a, b| {
            let d = |p: Vec3| tangent(p - s.feet, s.up).length();
            d(a.2).total_cmp(&d(b.2))
        })
        .copied();
    let Some((site, index, at)) = target else {
        // None drawn: walk to the nearest town, once in the run (a failed
        // seek resets the act, and asking again looped, 2026-11-23: "lost
        // the place sought" every frame in a town at night, its people
        // home), then wait for someone to come out.
        if !bot.sought_town && bot.injected.is_empty() {
            info!("showcase: talk: no townsfolk in sight; walking to a town");
            bot.sought_town = true;
            bot.injected.push_back(file::Act::Seek("town".into()));
            return Status::Running;
        }
        if bot.act_s > 120.0 {
            return Status::Fail(format!(
                "no townsfolk left to talk to ({} of {n})",
                bot.count
            ));
        }
        return Status::Running;
    };
    let dist = tangent(at - s.feet, s.up).length();
    if dist > 1.8 {
        if bot.walk_to(s, out, at, 1.6) == Walked::Stuck {
            info!("showcase: talk: stuck on the way to {site}:{index}; another");
            bot.talked.insert((site, index));
        }
        bot.phase_s = 0.0;
    } else {
        // At their chest, as the talk's own reach measures it.
        bot.aim_at(s, out, at + s.up * 1.0);
        if bot.phase_s > 0.6 && s.screen == Screen::Playing {
            bot.talking_to = Some((site, index));
            out.taps.push(KeyCode::KeyF);
            bot.phase_s = 0.0;
        }
    }
    if bot.act_s > 600.0 {
        return Status::Fail(format!("talked to {} of {n} townsfolk", bot.count));
    }
    Status::Running
}

/// Trade at the town's trader (`mission-playthrough` design 6,
/// "first-trade"): townsfolk talked to until one offers TRADE (the town picks
/// its trader from its people; the bot asks as a player does), TRADE
/// pressed, `sell` goods sold one press at a time from the first row the
/// trader buys, `buy` presses on the buy rows in turn, and the talk shut.
/// `count` counts the sells, `tries` the buy presses.
fn trade(bot: &mut Bot, sell: u32, buy: u32, s: &Sight, out: &mut Intent) -> Status {
    use super::talk::TalkAction;
    let pressing = bot.phase_s > 0.7;
    match s.screen {
        Screen::Talk => {
            let shut = if !s.talk_buttons.contains(&TalkAction::Trade) {
                // Not the trader: shut it and ask another.
                if let Some(who) = bot.talking_to.take() {
                    bot.not_trader.insert(who);
                    info!("showcase: trade: {}:{} is not the trader", who.0, who.1);
                }
                true
            } else {
                bot.count >= sell && bot.tries >= buy
            };
            if pressing {
                if shut {
                    out.taps.push(KeyCode::KeyF);
                } else {
                    bot.talking_to = None;
                    out.click = Some(Click::Talk(TalkAction::Trade));
                }
                bot.phase_s = 0.0;
            }
            return Status::Running;
        }
        Screen::Trade => {
            if !pressing {
                return Status::Running;
            }
            bot.phase_s = 0.0;
            let sells: Vec<&TalkAction> = s
                .talk_buttons
                .iter()
                .filter(|a| matches!(a, TalkAction::Sell(_)))
                .collect();
            let buys: Vec<&TalkAction> = s
                .talk_buttons
                .iter()
                .filter(|a| matches!(a, TalkAction::Buy(_)))
                .collect();
            if bot.count < sell {
                let Some(action) = sells.first() else {
                    return Status::Fail("the trader buys nothing the pack holds".into());
                };
                info!("showcase: trade: {action:?}");
                out.click = Some(Click::Talk((*action).clone()));
                bot.count += 1;
            } else if bot.tries < buy {
                if buys.is_empty() {
                    return Status::Fail("the trader sells nothing".into());
                }
                let action = buys[bot.tries as usize % buys.len()];
                info!("showcase: trade: {action:?}");
                out.click = Some(Click::Talk(action.clone()));
                bot.tries += 1;
            } else {
                // Done: F leaves every talk panel at once.
                out.taps.push(KeyCode::KeyF);
            }
            return Status::Running;
        }
        Screen::Playing if bot.count >= sell && bot.tries >= buy => return Status::Done,
        _ => {}
    }
    // Out in the world: the nearest townsperson not yet asked.
    let target = s
        .talkers
        .iter()
        .filter(|(site, index, _)| !bot.not_trader.contains(&(*site, *index)))
        .min_by(|a, b| {
            let d = |p: Vec3| tangent(p - s.feet, s.up).length();
            d(a.2).total_cmp(&d(b.2))
        })
        .copied();
    let Some((site, index, at)) = target else {
        if bot.act_s > 120.0 {
            return Status::Fail("no townsperson offers trade".into());
        }
        return Status::Running;
    };
    let dist = tangent(at - s.feet, s.up).length();
    if dist > 1.8 {
        if bot.walk_to(s, out, at, 1.6) == Walked::Stuck {
            bot.not_trader.insert((site, index));
        }
        bot.phase_s = 0.0;
    } else {
        bot.aim_at(s, out, at + s.up * 1.0);
        if bot.phase_s > 0.6 && s.screen == Screen::Playing {
            bot.talking_to = Some((site, index));
            out.taps.push(KeyCode::KeyF);
            bot.phase_s = 0.0;
        }
    }
    if bot.act_s > 600.0 {
        return Status::Fail(format!(
            "sold {} of {sell}, bought {} of {buy}",
            bot.count, bot.tries
        ));
    }
    Status::Running
}

/// One town job, played through (`mission-playthrough` design 6,
/// "first-job"). A done job is handed in at the giver's board; a taken one
/// is worked (its acts injected: a trade sells at the trader, a fish job
/// fishes, a mine job digs stone); with none taken, the giver's board is
/// opened and its first posted job taken, given back if it is not a kind the
/// bot plays. `count` is set once a job is handed in.
fn job(bot: &mut Bot, s: &Sight, out: &mut Intent) -> Status {
    use super::talk::TalkAction;
    use pbd_core::economy::jobs::JobKind;
    let plays = |k: JobKind| matches!(k, JobKind::Trade | JobKind::Fish | JobKind::Mine);
    let done = s.jobs.iter().find(|j| j.3).copied();
    let pending = s.jobs.iter().find(|j| !j.3 && plays(j.1)).copied();
    let foreign = s.jobs.iter().find(|j| !j.3 && !plays(j.1)).copied();
    let pressing = bot.phase_s > 0.7;
    if bot.count > 0 && s.screen == Screen::Playing {
        return Status::Done;
    }
    // A job in hand to work: its acts, then back here.
    if done.is_none()
        && foreign.is_none()
        && let Some((id, kind, count, _)) = pending
        && s.screen == Screen::Playing
    {
        if !bot.injected.is_empty() {
            return Status::Running;
        }
        let times = match bot.job_worked {
            Some((was, n)) if was == id => n,
            _ => 0,
        };
        if times >= 3 {
            return Status::Fail(format!("the {kind:?} job is not done after three goes"));
        }
        bot.job_worked = Some((id, times + 1));
        info!("showcase: job: working the {kind:?} job ({count})");
        match kind {
            JobKind::Trade => bot.injected.push_back(file::Act::Trade(count, 0)),
            JobKind::Fish => {
                bot.injected.push_back(file::Act::Hand("rod".into()));
                bot.injected
                    .push_back(file::Act::Fish(file::Until::Times(count)));
            }
            _ => {
                bot.injected.push_back(file::Act::Hand("pickaxe".into()));
                bot.injected
                    .push_back(file::Act::Mine(file::Until::Times(count), 2));
            }
        }
        return Status::Running;
    }
    match s.screen {
        Screen::Talk => {
            let work = s.talk_buttons.contains(&TalkAction::Work);
            if !work && let Some(who) = bot.talking_to.take() {
                bot.not_giver.insert(who);
                info!("showcase: job: {}:{} gives no work", who.0, who.1);
            }
            if pressing {
                if work && bot.count == 0 {
                    bot.talking_to = None;
                    out.click = Some(Click::Talk(TalkAction::Work));
                } else {
                    out.taps.push(KeyCode::KeyF);
                }
                bot.phase_s = 0.0;
            }
            return Status::Running;
        }
        Screen::Board => {
            if !pressing {
                return Status::Running;
            }
            bot.phase_s = 0.0;
            // Handed in: out, and nothing more taken (2026-11-23: still on
            // the board after the hand-in, it took a hunt job, gave it back
            // and called the board empty).
            if bot.count > 0 {
                out.taps.push(KeyCode::KeyF);
                return Status::Running;
            }
            let press = if let Some((id, ..)) = done {
                bot.count = 1;
                info!("showcase: job: handing in {id}");
                Some(TalkAction::HandIn(id))
            } else if let Some((id, kind, ..)) = foreign {
                info!("showcase: job: giving back the {kind:?} job");
                bot.skipped_jobs.insert(id);
                Some(TalkAction::Abandon(id))
            } else if pending.is_some() {
                None
            } else {
                s.talk_buttons
                    .iter()
                    .find(|a| matches!(a, TalkAction::Take(id) if !bot.skipped_jobs.contains(id)))
                    .cloned()
            };
            match press {
                Some(action) => out.click = Some(Click::Talk(action)),
                // Nothing to press here: out, F leaves every panel.
                None => {
                    if pending.is_none() && done.is_none() {
                        return Status::Fail("no job on the board the bot plays".into());
                    }
                    out.taps.push(KeyCode::KeyF);
                }
            }
            return Status::Running;
        }
        _ => {}
    }
    // Out in the world: the nearest townsperson not known to give no work.
    let target = s
        .talkers
        .iter()
        .filter(|(site, index, _)| !bot.not_giver.contains(&(*site, *index)))
        .min_by(|a, b| {
            let d = |p: Vec3| tangent(p - s.feet, s.up).length();
            d(a.2).total_cmp(&d(b.2))
        })
        .copied();
    let Some((site, index, at)) = target else {
        if bot.act_s > 120.0 {
            // Nobody in reach gives work here (2026-11-27: Holingmouth's five,
            // four drawn, none the giver): on to the next town and ask there,
            // twice at most.
            // First back into the middle of this town (a rescue or a
            // shore walk can leave the giver past the drawing range), then
            // the next town, twice.
            if bot.job_towns < 3 {
                bot.job_towns += 1;
                let next = if bot.job_towns == 1 {
                    "town"
                } else {
                    "other-town"
                };
                info!("showcase: job: no giver in reach here; seeking {next}");
                bot.not_giver.clear();
                bot.injected.push_back(file::Act::Seek(next.into()));
                bot.act_s = 0.0;
                return Status::Running;
            }
            return Status::Fail("no townsperson gives work".into());
        }
        return Status::Running;
    };
    let dist = tangent(at - s.feet, s.up).length();
    if dist > 1.8 {
        if bot.walk_to(s, out, at, 1.6) == Walked::Stuck {
            bot.not_giver.insert((site, index));
        }
        bot.phase_s = 0.0;
    } else {
        bot.aim_at(s, out, at + s.up * 1.0);
        if bot.phase_s > 0.6 && s.screen == Screen::Playing {
            bot.talking_to = Some((site, index));
            out.taps.push(KeyCode::KeyF);
            bot.phase_s = 0.0;
        }
    }
    if bot.act_s > 1800.0 {
        return Status::Fail("no job handed in in half an hour".into());
    }
    Status::Running
}

/// A town's furniture used as a player uses it (`Act::Furniture`): the
/// nearest piece of the use asked for, walked to, aimed at and F pressed. A
/// seat or bed is sat or lain on a moment and left with F; a store is
/// opened, its coins (or else one stack) taken and shut. A piece that does
/// not take the bot (held by a townsperson, or missed) is passed over.
/// `count` is set once the use is done.
fn furniture(bot: &mut Bot, what: &str, s: &Sight, out: &mut Intent) -> Status {
    use pbd_core::furniture::Use;
    let wants = |kind: pbd_core::furniture::Kind| {
        matches!(
            (what, kind.use_()),
            ("sit", Use::Seat { .. }) | ("lie", Use::Bed { .. }) | ("loot", Use::Store { .. })
        )
    };
    let pressing = bot.phase_s > 0.7;
    // Sat or lain: a moment there, a still, then up with F.
    if s.sitting {
        bot.piece_pressed = None;
        if bot.count == 0 && bot.phase_s > 2.5 {
            info!("showcase: furniture: {what} done, getting up");
            bot.want_still = true;
            bot.count = 1;
            bot.phase_s = 0.0;
        } else if bot.count == 1 && bot.phase_s > 1.0 {
            out.taps.push(KeyCode::KeyF);
            bot.phase_s = 0.0;
        }
        return Status::Running;
    }
    // A container open: its coins, else a stack, then shut.
    if s.screen == Screen::Pack
        && let Some((id, coins, first)) = s.store_open
    {
        bot.piece_pressed = None;
        if !pressing {
            return Status::Running;
        }
        bot.phase_s = 0.0;
        if bot.count == 0 {
            if coins > 0 {
                info!("showcase: furniture: taking {coins} coins from {id}");
                out.click = Some(Click::Coins);
                bot.count = 1;
            } else if let Some(k) = first {
                info!("showcase: furniture: taking slot {k} of {id}");
                out.click = Some(Click::Cell(super::furniture::STORE_AT + k));
                out.lmb_tap = true;
                bot.count = 1;
            } else {
                info!("showcase: furniture: {id} is empty");
                bot.pieces_passed.insert(id);
                out.taps.push(KeyCode::Tab);
            }
        } else {
            bot.want_still = true;
            out.taps.push(KeyCode::Tab);
        }
        return Status::Running;
    }
    if bot.count > 0 && s.screen == Screen::Playing {
        return Status::Done;
    }
    // F pressed and nothing took the bot: pass that piece over.
    if let Some(id) = bot.piece_pressed
        && bot.phase_s > 1.5
    {
        info!("showcase: furniture: {id} did not take the bot");
        bot.pieces_passed.insert(id);
        bot.piece_pressed = None;
    }
    let target = s
        .pieces
        .iter()
        .filter(|(id, kind, _, site)| {
            site.is_some() && wants(*kind) && !bot.pieces_passed.contains(id)
        })
        .min_by(|a, b| {
            let d = |p: Vec3| tangent(p - s.feet, s.up).length();
            d(a.2).total_cmp(&d(b.2))
        })
        .copied();
    let Some((id, kind, at, _)) = target else {
        if bot.act_s > 120.0 {
            return Status::Fail(format!("no town piece to {what}"));
        }
        return Status::Running;
    };
    let dist = tangent(at - s.feet, s.up).length();
    if dist > 1.3 {
        if bot.walk_to(s, out, at, 1.1) == Walked::Stuck {
            info!("showcase: furniture: no way to {kind:?} {id}");
            bot.pieces_passed.insert(id);
        }
        bot.phase_s = 0.0;
    } else {
        bot.aim_at(s, out, at);
        if bot.piece_pressed.is_none() && bot.phase_s > 0.6 && s.screen == Screen::Playing {
            info!("showcase: furniture: F at {kind:?} {id}");
            bot.piece_pressed = Some(id);
            out.taps.push(KeyCode::KeyF);
            bot.phase_s = 0.0;
        }
    }
    if bot.act_s > 600.0 {
        return Status::Fail(format!("did not {what} in ten minutes"));
    }
    Status::Running
}

fn tame(bot: &mut Bot, species: &str, s: &Sight, out: &mut Intent) -> Status {
    if s.tally.tamed > bot.mark.tamed {
        return Status::Done;
    }
    // The nearest wild one whose food is carried.
    let target = animals(s, species)
        .filter(|(a, sp)| {
            a.wild
                && sp.refusal().is_none()
                && sp.keep.as_ref().is_some_and(|k| {
                    (0..CARRIED).any(|i| s.slots.get(i).is_some_and(|st| k.eats(st.item)))
                })
        })
        // A female first, for the eggs, milk or wool the herding asks
        // for later; the nearest of those.
        // The nearest, a hen before a cock unless the cock is much nearer
        // (a hen lays the eggs the herding asks for later).
        .min_by(|a, b| {
            let cost = |x: &pbd_app::husbandry::Seen| {
                x.pos.distance(s.feet) + if x.female { 0.0 } else { 15.0 }
            };
            cost(&a.0).total_cmp(&cost(&b.0))
        });
    let Some((animal, sp)) = target else {
        // Wild ones in sight but nothing they eat carried: dig turf for them
        // first, as a player would (2026-11-21: woolbacks passed by for want
        // of wheat or turf, then "no wild woolback found").
        let hungry = animals(s, species).any(|(a, sp)| {
            a.wild
                && sp.refusal().is_none()
                && sp
                    .keep
                    .as_ref()
                    .is_some_and(|k| k.foods.iter().any(|f| f.is(Item::Block(Material::Grass))))
        });
        if hungry && bot.injected.is_empty() && !bot.fed_turf {
            info!("showcase: tame: {species} in sight, nothing it eats carried; digging turf");
            bot.fed_turf = true;
            bot.injected.push_back(file::Act::Hand("shovel".into()));
            bot.injected.push_back(file::Act::Dig(
                file::Until::Have("block:grass".into(), 4),
                1,
            ));
            bot.injected.push_back(file::Act::Hand("hand".into()));
            return Status::Running;
        }
        // None in sight: look further, for up to 90 s from losing them.
        if bot.phase != LOST {
            bot.phase = LOST;
            bot.phase_s = 0.0;
        }
        // Not in sight: head for the nearest herd of the kind, as a player
        // walks back to one seen on the way (2026-11-21: blind walks off a
        // beach met none, and the third went into the sea). Read from the
        // same grid the game places herds by; nothing is moved or spawned.
        if bot.herd_goal.is_none() {
            bot.herd_goal = nearest_herd(s, species);
            match bot.herd_goal {
                Some(at) => info!(
                    "showcase: tame: no {species} in sight; the nearest herd is {:.0} m off",
                    tangent(at - s.feet, s.up).length()
                ),
                None => return Status::Fail(format!("no wild {species} within 1.2 km")),
            }
        }
        if let Some(at) = bot.herd_goal {
            // On the way the clock stays at nought; at the herd, half a
            // minute to see one before giving up.
            match bot.walk_to(s, out, at, 25.0) {
                Walked::There if bot.phase_s > 30.0 => {
                    return Status::Fail(format!("no wild {species} at its herd"));
                }
                Walked::There => {}
                Walked::Going => bot.phase_s = 0.0,
                Walked::Stuck => return Status::Fail(format!("stuck on the way to a {species}")),
            }
        }
        return Status::Running;
    };
    if bot.phase == LOST {
        // Found again: food in hand, then walk up as before.
        bot.phase = 0;
        bot.phase_s = 0.0;
    }
    let keep = sp.keep.clone().expect("tameable");
    if bot.phase == 0 {
        match bot.select(s, out, &|item| keep.eats(item)) {
            Status::Done => bot.next_phase(),
            // None left: turf dug for it, once, then on.
            Status::Fail(_)
                if !bot.fed_turf
                    && bot.injected.is_empty()
                    && keep
                        .foods
                        .iter()
                        .any(|f| f.is(Item::Block(Material::Grass))) =>
            {
                info!("showcase: tame: no food left; digging turf");
                bot.fed_turf = true;
                bot.injected.push_back(file::Act::Hand("shovel".into()));
                bot.injected.push_back(file::Act::Dig(
                    file::Until::Have("block:grass".into(), 6),
                    1,
                ));
                bot.injected.push_back(file::Act::Hand("hand".into()));
            }
            Status::Fail(why) => return Status::Fail(format!("food: {why}")),
            Status::Running => {}
        }
        return Status::Running;
    }
    // The food in hand eaten up (two wheat, 25 trust each, and trust wants
    // 100): more from the pack before waiting on (2026-11-21: it waited with
    // nothing in hand until it gave up, turf still in the pack).
    if !s.slots.held().is_some_and(|st| keep.eats(st.item)) {
        info!("showcase: tame: nothing it eats in hand; fetching more");
        bot.phase = 0;
        bot.phase_s = 0.0;
        return Status::Running;
    }
    let dist = tangent(animal.pos - s.feet, s.up).length();
    let centre = animal.pos + animal.pos.normalize() * 0.35;
    match bot.phase {
        1 => {
            // Near, but outside the distance a moving player scares it at
            // (`taming.fear_moving_m`), then still; or a few steps in from
            // where it would not come.
            // Inside the distance it comes to a still player with food
            // (`taming.fear_moving_m`, 9 m) and outside the one food in
            // hand still scares it at (`fear_still_m`, 4.5 m).
            let far = dist > 12.0;
            let stop = if far || bot.tries == 0 {
                7.0
            } else {
                (dist - 2.5).max(2.5)
            };
            // Waiting in water bobs (a moving player to it): only on dry feet.
            if (bot.walk_to(s, out, animal.pos, stop) == Walked::There
                || (!far && bot.phase_s > 8.0))
                && !feet_wet(s)
            {
                bot.next_phase();
            }
        }
        _ => {
            // Still, food in hand, looking at it; feed it when it comes.
            bot.aim_at(s, out, centre);
            if (bot.phase_s % 4.0) < s.dt {
                info!(
                    "showcase: waiting for the {} at {dist:.1} m, {:?} in hand, {} wild in sight",
                    sp.name(),
                    s.slots.held().map(|st| st.item),
                    animals(s, species).filter(|(a, _)| a.wild).count()
                );
            }
            if dist < 2.3 && bot.phase_s > 1.1 && s.screen == Screen::Playing {
                out.taps.push(KeyCode::KeyF);
                bot.phase_s = 0.0;
            }
            if dist > 3.0 && bot.phase_s > 10.0 {
                bot.phase = 1;
                bot.phase_s = 0.0;
                bot.tries += 1;
            }
        }
    }
    // The walk to the herd can be long (the herd finder): ten minutes all in.
    if bot.act_s > 600.0 {
        return Status::Fail(format!("the {} never trusted", sp.name()));
    }
    Status::Running
}

/// A ring of fence round the cell underfoot and its neighbours, walked
/// round, the gate last.
fn pen(bot: &mut Bot, s: &Sight, out: &mut Intent) -> Status {
    let records = s.fine.set.finest_records();
    if bot.phase == 0 {
        let Some(c) = s.contact.finest_cell(s.up) else {
            return Status::Running;
        };
        let nb = &s.fine.set.finest_neighbors;
        let inner: HashSet<usize> = std::iter::once(c)
            .chain(nb[c][..records[c].degree()].iter().map(|&n| n as usize))
            .collect();
        let centre = Vec3::from_slice(&records[c].direction_height[..3]).normalize();
        let east = Vec3::Y.cross(centre).normalize_or(Vec3::X);
        let north = centre.cross(east);
        let mut edges: Vec<(f32, Vec3, Vec3)> = Vec::new();
        for &i in &inner {
            let ci = Vec3::from_slice(&records[i].direction_height[..3]).normalize();
            for &n in &nb[i][..records[i].degree()] {
                if inner.contains(&(n as usize)) {
                    continue;
                }
                let cn = Vec3::from_slice(&records[n as usize].direction_height[..3]).normalize();
                let mid = (ci + cn).normalize();
                // Well inside the inner cell, so the ray's hit is on its
                // ground and this edge is the nearest of its edges.
                let aim = (mid * 0.8 + ci * 0.2).normalize();
                let aim = aim * (planet_radius() + records[i].direction_height[3]);
                let stand = ci * (planet_radius() + records[i].direction_height[3]);
                let rel = tangent(mid - centre, centre);
                let angle = rel.dot(north).atan2(rel.dot(east));
                edges.push((angle, aim, stand));
            }
        }
        edges.sort_by(|a, b| a.0.total_cmp(&b.0));
        bot.pen_edges = edges.into_iter().map(|e| (e.1, e.2)).collect();
        bot.pen_centre = Some(centre * (planet_radius() + records[c].direction_height[3]));
        bot.pieces = pbd_core::husbandry::record::pieces(&s.save.records).len();
        bot.count = 0;
        info!("showcase: a pen of {} edges", bot.pen_edges.len());
        bot.next_phase();
        return Status::Running;
    }
    let total = bot.pen_edges.len() as u32;
    let pieces = pbd_core::husbandry::record::pieces(&s.save.records).len();
    if pieces > bot.pieces {
        bot.pieces = pieces;
        bot.count += 1;
        bot.tries = 0;
        bot.phase = 1;
        bot.phase_s = 0.0;
        bot.sel = (0, 0.0);
    }
    if bot.count >= total {
        return Status::Done;
    }
    let gate = bot.count + 1 == total;
    let (aim, stand) = bot.pen_edges[bot.count as usize];
    match bot.phase {
        1 => {
            let piece = if gate { "gate" } else { "fence" };
            match bot.select(s, out, &|item| wanted(piece, item)) {
                Status::Done => bot.next_phase(),
                Status::Fail(why) => return Status::Fail(format!("{piece}: {why}")),
                Status::Running => {}
            }
        }
        2 => {
            if bot.walk_to(s, out, stand, 0.9) != Walked::Going || bot.phase_s > 10.0 {
                bot.next_phase();
            }
        }
        _ => {
            let aimed = bot.aim_at(s, out, aim);
            if aimed && bot.phase_s > 0.3 && bot.tries < 3 {
                out.rmb_tap = true;
                bot.phase_s = -0.6;
                bot.tries += 1;
            }
            if bot.phase_s > 3.0 || (bot.tries >= 3 && bot.phase_s > 0.5) {
                bot.tries = 0;
                warn!("showcase: no piece on pen edge {}", bot.count);
                bot.count += 1;
                bot.phase = 1;
                bot.phase_s = 0.0;
            }
        }
    }
    Status::Running
}

/// Lead a kept animal into the pen: F to have it follow, walk in, F to let
/// it stay.
fn lead(bot: &mut Bot, species: &str, s: &Sight, out: &mut Intent) -> Status {
    if s.tally.penned > bot.mark.penned {
        return Status::Done;
    }
    let Some(centre) = bot.pen_centre else {
        return Status::Fail("no pen built".into());
    };
    let kept = animals(s, species).filter(|(a, _)| !a.wild).min_by(|a, b| {
        let fa = !a.0.following as u8;
        let fb = !b.0.following as u8;
        fa.cmp(&fb).then(
            a.0.pos
                .distance(s.feet)
                .total_cmp(&b.0.pos.distance(s.feet)),
        )
    });
    let Some((animal, _)) = kept else {
        return Status::Fail(format!("no kept {species} in sight"));
    };
    let centre_of = animal.pos + animal.pos.normalize() * 0.35;
    match bot.phase {
        0 => {
            if animal.following {
                bot.phase = 2;
                bot.phase_s = 0.0;
            } else if bot.walk_to(s, out, animal.pos, 1.8) == Walked::There {
                bot.next_phase();
            }
        }
        1 => {
            let aimed = bot.aim_at(s, out, centre_of);
            if aimed && bot.phase_s > 0.4 {
                out.taps.push(KeyCode::KeyF);
                bot.phase_s = -0.8;
            }
            if animal.following {
                bot.next_phase();
            } else if bot.phase_s > 4.0 {
                bot.phase = 0;
                bot.phase_s = 0.0;
            }
        }
        2 => {
            if bot.walk_to(s, out, centre, 0.8) == Walked::There {
                bot.next_phase();
            }
        }
        _ => {
            let near = animal.pos.distance(s.feet) < 2.4;
            let aimed = bot.aim_at(s, out, centre_of);
            if near && aimed && bot.phase_s > 1.0 {
                out.taps.push(KeyCode::KeyF);
                bot.phase_s = -1.0;
            }
            if !animal.following && bot.phase_s > 2.0 {
                bot.phase = 0;
                bot.phase_s = 0.0;
            }
        }
    }
    if bot.act_s > 90.0 {
        return Status::Fail(format!("the {species} never went in the pen"));
    }
    Status::Running
}

/// F on a kept animal until it gives what it has.
fn collect(bot: &mut Bot, species: &str, s: &Sight, out: &mut Intent) -> Status {
    if s.tally.collected > bot.mark.collected {
        return Status::Done;
    }
    let kept = animals(s, species).filter(|(a, _)| !a.wild).min_by(|a, b| {
        (!a.0.female as u8).cmp(&(!b.0.female as u8)).then(
            a.0.pos
                .distance(s.feet)
                .total_cmp(&b.0.pos.distance(s.feet)),
        )
    });
    let Some((animal, _)) = kept else {
        return Status::Fail(format!("no kept {species} in sight"));
    };
    let centre = animal.pos + animal.pos.normalize() * 0.35;
    match bot.phase {
        0 => {
            if bot.walk_to(s, out, animal.pos, 1.8) == Walked::There {
                bot.next_phase();
            }
        }
        _ => {
            let aimed = bot.aim_at(s, out, centre);
            if aimed && bot.phase_s > 0.5 {
                out.taps.push(KeyCode::KeyF);
                bot.phase_s = -1.5;
            }
            if animal.pos.distance(s.feet) > 2.6 {
                bot.phase = 0;
            }
        }
    }
    if bot.act_s > 60.0 {
        return Status::Fail(format!("nothing collected from the {species}"));
    }
    Status::Running
}

/// Eat a dish: in hand, the right button.
fn eat(bot: &mut Bot, name: &str, s: &Sight, out: &mut Intent) -> Status {
    if s.tally.ate > bot.mark.ate {
        return Status::Done;
    }
    if bot.phase == 0 {
        let name = name.to_string();
        match bot.select(s, out, &|item| wanted(&name, item)) {
            Status::Done => bot.next_phase(),
            Status::Fail(why) => return Status::Fail(format!("{name}: {why}")),
            Status::Running => {}
        }
        return Status::Running;
    }
    bot.steer(s, out, s.heading, 0.0);
    if bot.phase_s > 0.6 {
        out.rmb_tap = true;
        bot.phase_s = -1.0;
    }
    if bot.act_s > 10.0 {
        return Status::Fail(format!("the {name} was never eaten"));
    }
    Status::Running
}

/// The caption bar: small, bottom-centre, over the hotbar, in the kit's
/// lettering (`step-videos` 2.2). Showcase runs only.
pub fn spawn_caption(mut commands: Commands) {
    commands.spawn((
        pbd_app::ui_kit::KitText::new(Localized::empty(), pbd_app::ui_kit::LABEL)
            .outline(pbd_app::ui_kit::INK),
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            bottom: px(super::slots::HOTBAR_BOTTOM + super::slots::SLOT * 2.0 + 14.0),
            margin: UiRect::left(px(-300)),
            width: px(600),
            justify_content: JustifyContent::Center,
            ..default()
        },
        CaptionText,
    ));
}

/// No debug readout in a showcase (`step-videos` 5.4): the near-field and
/// position lines at the top left are hidden.
pub fn hide_readout(mut lines: Query<&mut Visibility, With<super::hud::NearFieldText>>) {
    for mut v in &mut lines {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
}

/// With `--showcase-stills`, one throwaway screenshot while the loading
/// screen is up, so the screenshot's pipeline is made in the prewarm and
/// not as a `LATE_PIPELINE` at the first still.
pub fn warm_stills(mut commands: Commands, player: Res<Player>, mut done: Local<bool>) {
    if *done || player.stills.is_none() {
        return;
    }
    *done = true;
    commands
        .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
        .observe(|_: On<bevy::render::view::screenshot::ScreenshotCaptured>| {});
}

#[cfg(test)]
mod tests {
    /// The ground round a station is never dug: its neighbours and the
    /// block under it, but a block over the head still is, and ground
    /// farther off is.
    #[test]
    fn the_ground_round_a_station_is_spared() {
        use bevy::math::Vec3;
        let up = Vec3::Y;
        let fire = Vec3::new(0.0, 10.0, 0.0);
        assert!(super::station_spares(fire, fire - up * 0.5, up), "under it");
        assert!(
            super::station_spares(fire, fire + Vec3::X * 2.8, up),
            "beside it"
        );
        assert!(
            super::station_spares(fire, fire + Vec3::X * 4.5 - up * 2.0, up),
            "a hole beside it"
        );
        assert!(
            !super::station_spares(fire, fire + Vec3::X * 2.0 + up * 2.2, up),
            "over the head"
        );
        assert!(
            !super::station_spares(fire, fire + Vec3::X * 6.0, up),
            "farther off"
        );
    }

    /// A missed station aim never repeats the same plan twice running: it
    /// aims elsewhere, backs off, climbs out, and the aim point moves.
    #[test]
    fn a_pillar_is_done_at_its_height() {
        assert!(!super::pillar_done(10.0, 12.0, 4));
        assert!(super::pillar_done(10.0, 13.8, 4));
    }

    #[test]
    fn a_hunt_in_a_hole_climbs_out_first() {
        use super::hunt_climbs;
        assert!(hunt_climbs(2.0, 5.0));
        assert!(!hunt_climbs(1.0, 5.0), "a step is walked");
        assert!(!hunt_climbs(2.0, 30.0), "far off, the walk plans its way");
    }

    #[test]
    fn a_missed_station_aim_tries_another_way() {
        use super::{StationRetry, station_aim_drop, station_retry};
        let ways: Vec<_> = (1..=4).map(station_retry).collect();
        assert_eq!(
            ways,
            [
                StationRetry::AimAgain,
                StationRetry::BackOff,
                StationRetry::ClimbOut,
                StationRetry::AimAgain
            ]
        );
        for m in 0..4 {
            assert_ne!(station_aim_drop(m), station_aim_drop(m + 1));
        }
    }

    use super::*;

    #[test]
    fn an_evening_hour_is_reached_later_that_night_too() {
        assert!(hour_reached(19.5, 19.4));
        assert!(!hour_reached(19.5, 15.0));
        assert!(hour_reached(19.5, 21.3));
        assert!(hour_reached(19.5, 2.0));
        assert!(!hour_reached(19.5, 6.0));
        assert!(!hour_reached(7.0, 21.0));
        assert!(hour_reached(7.0, 7.2));
    }

    #[test]
    fn a_drink_taps_only_while_f_would_drink() {
        assert!(!drink_tap_due(true, 0, 3, 1.0, 1.5));
        assert!(drink_tap_due(true, 0, 3, 1.5, 1.5));
        assert!(!drink_tap_due(false, 1, 3, 9.0, 1.5));
        assert!(!drink_tap_due(true, 3, 3, 9.0, 1.5));
    }

    #[test]
    fn waiting_out_the_night_is_not_stuck_but_waiting_under_water_is_watched() {
        assert!(waiting_is_not_stuck(Some(&file::Act::Hour(6.0)), false));
        assert!(waiting_is_not_stuck(Some(&file::Act::Wait(30.0)), false));
        assert!(!waiting_is_not_stuck(Some(&file::Act::Hour(6.0)), true));
        assert!(!waiting_is_not_stuck(Some(&file::Act::Walk(1.0)), false));
        assert!(!waiting_is_not_stuck(None, false));
    }

    /// Owner, 2026-12-01: "No such thing as stuck in this game. Place down
    /// blocks to rescue self". Under a roof in the water the bot digs up
    /// and builds; held on the ground it builds, cuts a step and digs up;
    /// with no blocks it only digs; it is freed by rising or moving on.
    #[test]
    fn the_unstick_digs_and_builds_its_way_out() {
        assert!(!roof_held(3.0, 0.0), "not yet");
        assert!(roof_held(5.0, 0.1), "under a roof");
        assert!(!roof_held(5.0, 0.5), "rising: no roof");
        assert!(!ground_held(60.0, 1.0, 4.0), "there already");
        assert!(!ground_held(60.0, 3.5, 40.0), "moving");
        assert!(ground_held(9.0, 1.0, 40.0), "held");
        // Sliding 4 m along a bank closes nothing toward a place 40 m off.
        assert!(
            ground_gain(40.0, 39.8, 0.0) < UNSTICK_GAIN_M,
            "along a bank"
        );
        assert!(ground_gain(40.0, 37.0, 0.0) >= UNSTICK_GAIN_M, "closing");
        assert!(
            ground_gain(40.0, 40.5, 2.0) >= UNSTICK_GAIN_M,
            "up the bank"
        );
        // Synthetic tracks through the one detector.
        let pit = detect_stuck(0.0, 0.0, 2.0, 4.0, 0.2, 0.0);
        let overhang = detect_stuck(5.0, 0.1, 0.0, 5.0, 0.0, 36.0);
        let water_rising = detect_stuck(5.0, 0.8, 0.0, 1.0, 0.0, 36.0);
        let ledge = detect_stuck(0.0, 0.0, 0.0, 9.0, 0.4, 30.0);
        let walking = detect_stuck(0.0, 0.0, 0.0, 9.0, 2.0, 30.0);
        assert_eq!(pit, Some(StuckBy::Held), "pit");
        assert_eq!(overhang, Some(StuckBy::Roof), "overhang");
        assert_eq!(water_rising, None, "coming up for air");
        assert_eq!(ledge, Some(StuckBy::Held), "ledge");
        assert_eq!(walking, None, "walking on");
        assert_eq!(unstick_move(StuckBy::Roof, 1.0, true), UnstickMove::DigUp);
        assert_eq!(unstick_move(StuckBy::Roof, 5.0, true), UnstickMove::Build);
        assert_eq!(unstick_move(StuckBy::Roof, 5.0, false), UnstickMove::DigUp);
        assert_eq!(unstick_move(StuckBy::Held, 1.0, true), UnstickMove::Build);
        assert_eq!(
            unstick_move(StuckBy::Held, 1.0, false),
            UnstickMove::CutStep
        );
        assert_eq!(unstick_move(StuckBy::Held, 8.0, true), UnstickMove::CutStep);
        assert_eq!(unstick_move(StuckBy::Held, 12.0, true), UnstickMove::DigUp);
        assert!(unstick_freed(StuckBy::Roof, 0.0, 0.0, 2.5, 0.0));
        assert!(unstick_freed(StuckBy::Roof, 1.6, 0.0, 0.0, 0.0));
        assert!(
            !unstick_freed(StuckBy::Roof, 0.5, 5.0, 0.0, 0.0),
            "sideways under the roof"
        );
        assert!(unstick_freed(StuckBy::Held, 0.0, 3.0, 0.0, 0.0));
        assert!(unstick_freed(StuckBy::Held, 2.6, 0.0, 0.0, 0.0));
        assert!(
            !unstick_freed(StuckBy::Held, 2.0, 0.0, 0.0, 0.0),
            "a jump's top"
        );
        assert!(!unstick_freed(StuckBy::Held, 1.0, 1.0, 9.0, 0.0));
        assert!(
            !unstick_freed(StuckBy::Held, 2.6, 0.0, 0.0, 2.9),
            "up 2.6 m in a hole 5.4 m deep is still in it"
        );
        // Blocks kept: a stack dug when under the keep.
        assert_eq!(blocks_to_gather(0), 2 * UNSTICK_KEEP);
        assert_eq!(blocks_to_gather(UNSTICK_KEEP - 1), UNSTICK_KEEP + 1);
        assert_eq!(blocks_to_gather(UNSTICK_KEEP), 0);
        assert!(junk_block(Item::Block(Material::Dirt)));
        assert!(!junk_block(Item::Block(Material::Campfire)));
        assert!(strands(&file::Act::Swim("reef".into())));
        assert!(!strands(&file::Act::Still));
    }

    /// Day pass, 2026-12-01: a hunt's climb out that makes no height is
    /// handed to the unstick, not tried again.
    #[test]
    fn a_walk_back_that_swings_in_place_gives_up_for_a_new_fire() {
        // The owner's "spinning back and forth": 99, 100, 98, 99 m for
        // minutes. The best stays 99 and the follow gives up at 30 s.
        let (mut best, mut since) = (99.0_f32, 0.0_f32);
        let mut last = FollowProgress::Holding;
        for (k, off) in [100.0, 98.0, 99.0, 101.0, 98.5, 99.0, 100.0]
            .iter()
            .cycle()
            .take(32)
            .enumerate()
        {
            let t = k as f32;
            last = follow_progress(best, *off, t - since);
            if last == FollowProgress::Nearer {
                (best, since) = (*off, t);
            }
            assert_ne!(last, FollowProgress::Nearer, "swinging is not nearer");
        }
        assert_eq!(last, FollowProgress::GiveUp);
        // A real walk back never gives up.
        let (mut best, mut since) = (140.0_f32, 0.0_f32);
        for k in 0..120 {
            let (t, off) = (k as f32, 140.0 - k as f32);
            let p = follow_progress(best, off, t - since);
            assert_ne!(p, FollowProgress::GiveUp);
            if p == FollowProgress::Nearer {
                (best, since) = (off, t);
            }
        }
    }

    #[test]
    fn a_hunts_climb_with_no_rise_and_a_drink_in_a_gorge() {
        // The map's river search samples a ring every two metres.
        assert_eq!(ring_samples(5.0), 72);
        assert!(std::f32::consts::TAU * 500.0 / ring_samples(500.0) as f32 <= 2.0);
        // And a drink in a river's gorge is no pit.
        assert_eq!(pit_below(true, true, 3.0), 0.0);
        assert_eq!(pit_below(false, true, 0.0), 2.0);
        assert!(detect_stuck(0.0, 1.0, pit_below(true, false, 3.0), 5.0, 0.0, 0.0).is_none());
        assert!(climb_no_rise(9.0, 0.2));
        assert!(
            under_water_bed(142, 144, true),
            "the sea bed below the feet"
        );
        assert!(!under_water_bed(144, 144, true), "the step at the feet");
        assert!(!under_water_bed(142, 144, false), "dry ground");
        assert!(hunt_too_high(16.1, 10.0), "a hen up a cliff is passed by");
        assert!(!hunt_too_high(6.0, 9.0), "a ledge is climbed");
        assert!(!climb_no_rise(9.0, 2.0), "risen: still climbing");
        assert!(!climb_no_rise(4.0, 0.0), "too soon to say");
    }

    /// Owner, 2026-12-01: "Use waypoints to get back to campfire, that's
    /// what they're for". A waypoint goes on the fire once from beside it,
    /// and from far off the marked fire is gone back to by it.
    #[test]
    fn the_campfire_is_marked_and_found_again_by_its_waypoint() {
        assert_eq!(fire_way(3.0, false, false), FireWay::Mark);
        assert_eq!(
            fire_way(3.0, false, true),
            FireWay::Walk,
            "a failed mark is not retried"
        );
        assert_eq!(fire_way(3.0, true, false), FireWay::Walk);
        assert_eq!(fire_way(230.0, true, false), FireWay::Follow);
        assert_eq!(
            fire_way(230.0, false, false),
            FireWay::Mark,
            "a far fire with no waypoint is marked from the map"
        );
        assert_eq!(
            fire_way(230.0, false, true),
            FireWay::Walk,
            "a failed far mark: the old way"
        );
    }

    /// Overnight 4: the drink's walk on stops with the feet wet, and a body
    /// whose eyes are under holds up and does not sip until they are out.
    #[test]
    fn a_drink_never_walks_into_the_river_and_drinks_head_out() {
        let bank = drink_step(false, false, false, None);
        assert!(bank.forward && !bank.rise && !bank.drink);
        let reached = drink_step(true, false, false, None);
        assert!(!reached.forward && reached.drink);
        let fell_in = drink_step(true, true, true, Some(0.5));
        assert!(!fell_in.forward && fell_in.rise && fell_in.back && !fell_in.drink);
        let wading = drink_step(false, true, false, None);
        assert!(wading.forward);
        assert!(!drink_step(false, true, true, None).forward);
        // Overnight 6: with the water known, the bank is where it stops.
        assert!(drink_step(false, false, false, Some(4.0)).forward);
        assert!(!drink_step(false, false, false, Some(1.0)).forward);
        assert!(!drink_step(false, true, false, Some(3.0)).forward);
    }

    /// Overnight 4: a bag deep beside a bank is fetched from the water.
    #[test]
    fn a_bag_under_a_ledge_is_reached_from_the_water() {
        assert_eq!(revive_under(30.0, 4.0, false, 0.0), BagWay::Walk);
        assert_eq!(revive_under(5.0, 0.5, false, 0.0), BagWay::Walk);
        assert_eq!(revive_under(5.0, 4.0, false, 0.0), BagWay::ToWater);
        assert_eq!(revive_under(5.0, 4.0, true, 3.0), BagWay::SwimDown);
        assert_eq!(revive_under(5.0, 4.0, true, 30.0), BagWay::Air);
    }

    #[test]
    fn a_pit_given_up_on_is_left_another_way_each_time() {
        let cands = vec![(7, 0.2), (3, 0.9), (5, -0.5)];
        assert_eq!(
            pit_exit_choice(cands.clone(), 0),
            Some(3),
            "best along the heading first"
        );
        assert_eq!(pit_exit_choice(cands.clone(), 1), Some(7), "then the next");
        assert_eq!(pit_exit_choice(cands.clone(), 2), Some(5));
        assert_eq!(pit_exit_choice(cands, 3), Some(3), "and round again");
        assert_eq!(pit_exit_choice(Vec::new(), 2), None);
        let turns: Vec<f32> = (1..=4)
            .map(|f| pit_leave_turn(f).to_degrees().round())
            .collect();
        assert_eq!(
            turns,
            vec![90.0, 180.0, 270.0, 90.0],
            "never the same way twice running"
        );
        let way = pit_leave_way(Vec3::X, Vec3::Y, 2);
        assert!(way.distance(-Vec3::X) < 1e-5);
    }

    #[test]
    fn the_hunt_chases_straight_only_near_and_unheld() {
        assert!(hunt_chases(10.0, false, 0.0));
        assert!(!hunt_chases(30.0, false, 0.0), "far: the planner");
        assert!(
            !hunt_chases(10.0, false, 3.0),
            "held at a wall: the planner"
        );
        assert!(!hunt_chases(10.0, true, 0.0));
    }

    #[test]
    fn the_hunt_sprints_only_at_a_live_animal_far_off() {
        assert!(hunt_sprints(20.0, false, true));
        assert!(!hunt_sprints(4.0, false, true), "near: walk in and strike");
        assert!(!hunt_sprints(20.0, true, true), "a kill does not run");
        assert!(!hunt_sprints(20.0, false, false), "not with a panel open");
    }

    #[test]
    fn a_far_station_is_gathered_for_stone_and_logs_only() {
        let stone = gather_for(pbd_core::station::item_named("stone").unwrap(), 5).expect("stone");
        assert_eq!(
            stone[1],
            file::Act::PickUp(file::Until::Have("stone".into(), 5))
        );
        assert_eq!(
            stone[3],
            file::Act::Dig(file::Until::Have("stone".into(), 5), 2)
        );
        let logs = gather_for(pbd_core::station::item_named("log").unwrap(), 2).expect("logs");
        assert_eq!(logs[0], file::Act::Hand("axe".into()));
        assert!(gather_for(Item::Block(Material::Soil), 1).is_none());
    }

    #[test]
    fn a_chest_and_bench_get_planks_enough_for_both() {
        assert_eq!(planks_crafts(0, 14), 4);
        assert_eq!(planks_crafts(2, 8), 2);
        assert_eq!(planks_crafts(9, 8), 0);
    }

    #[test]
    fn a_revive_sinks_onto_a_bag_under_it_only() {
        assert!(revive_sinks(1.0, 17.0));
        assert!(!revive_sinks(10.0, 17.0), "far across: swim to it first");
        assert!(!revive_sinks(1.0, 0.5), "on the same ground: walk over it");
    }

    #[test]
    fn a_panel_left_up_is_shut_after_eight_seconds() {
        assert!(!stale_panel(2.0));
        assert!(stale_panel(8.5));
    }

    #[test]
    fn a_swim_counts_where_the_missions_do() {
        assert!(swum_here(-3.0, -0.5));
        assert!(!swum_here(-0.5, -0.5));
        assert!(!swum_here(-3.0, 0.2));
        assert!(dive_needs_sea(-1.0, true));
        assert!(dive_needs_sea(-5.0, false));
        assert!(!dive_needs_sea(-5.0, true));
    }

    #[test]
    fn a_dive_swims_out_to_three_metres_then_lets_go() {
        assert!(dive_swims_out(1.0));
        assert!(dive_swims_out(-2.0));
        assert!(!dive_swims_out(-4.0));
    }

    #[test]
    fn a_hotbar_stack_is_moved_into_the_pack_in_order() {
        assert_eq!(stash_step(0, 0.0, false), Some(Stash::Open));
        assert_eq!(
            stash_step(1, 0.2, true),
            None,
            "waits for the pack to settle"
        );
        assert_eq!(stash_step(1, 0.6, true), Some(Stash::Pick));
        assert_eq!(stash_step(1, 1.0, false), None);
        assert_eq!(stash_step(1, 3.5, false), Some(Stash::Restart));
        assert_eq!(stash_step(2, 0.5, true), Some(Stash::Put));
        assert_eq!(stash_step(3, 0.5, true), Some(Stash::Close));
    }

    #[test]
    fn a_checkpoint_is_named_off_the_world_not_the_checkpoint_it_came_from() {
        assert_eq!(checkpoint_id("bot4", 9), "bot4-ckpt-9");
        assert_eq!(checkpoint_id("bot4-ckpt-9", 13), "bot4-ckpt-13");
    }
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn a_jump_is_tried_only_at_a_ledge_it_clears() {
        assert!(jump_clears(0.4));
        assert!(jump_clears(1.0), "one cell is jumped");
        assert!(!jump_clears(1.6), "a cell and a half is routed round");
        assert!(!jump_clears(2.0));
    }

    #[test]
    fn trapped_is_the_feet_under_the_ground() {
        assert!(!below_ground(10.0, 10.0));
        assert!(!below_ground(10.0, 9.5), "a step down is not a hole");
        assert!(below_ground(10.0, 8.9));
    }

    #[test]
    fn the_hunt_gives_up_an_animal_it_gets_no_nearer() {
        let at = Vec3::new(5.0, 0.0, 0.0);
        let HuntProgress::Closer(best) = hunt_progress(None, at, 20.0, 0.0) else {
            panic!("a new target starts the clock");
        };
        assert_eq!(
            hunt_progress(Some(best), at, 19.5, 30.0),
            HuntProgress::Holding
        );
        assert_eq!(
            hunt_progress(Some(best), at, 18.5, 50.0),
            HuntProgress::GiveUp
        );
        // Three metres nearer resets the clock.
        assert!(matches!(
            hunt_progress(Some(best), at, 16.5, 50.0),
            HuntProgress::Closer(_)
        ));
        // Another animal is a new target.
        assert!(matches!(
            hunt_progress(Some(best), at + Vec3::X * 10.0, 20.0, 50.0),
            HuntProgress::Closer(_)
        ));
    }

    #[test]
    fn the_stroke_button_follows_the_hand_that_holds_it() {
        use pbd_core::goods::Good;
        use pbd_core::inventory::Hands;
        let spear = Item::Good(Good::STONE_SPEAR);
        // Only a shovel in the tool slot: the left button uses it.
        let one = Hands {
            hotbar: None,
            slot: Some(Tool::Shovel),
            dual: false,
        };
        assert!(!stroke_on_right(&one, false));
        // Dual, a spear and a shovel: the strike on the left, the dig on
        // the right.
        let both = Hands {
            hotbar: Some(spear),
            slot: Some(Tool::Shovel),
            dual: true,
        };
        assert!(!stroke_on_right(&both, true));
        assert!(stroke_on_right(&both, false));
        // A block on the hotbar (not dual): the shovel stays on the left.
        let block = Hands {
            hotbar: Some(Item::Block(pbd_core::terrain::Material::Stone)),
            slot: Some(Tool::Shovel),
            dual: false,
        };
        assert!(!stroke_on_right(&block, false));
    }

    /// Turn the camera by the mouse's motion, as the walker's mouse-look
    /// does in the game: yaw about up, pitch about the camera's right.
    fn look(
        motion: Res<AccumulatedMouseMotion>,
        mut cameras: Query<&mut Transform, With<pbd_app::walking::WalkingCamera>>,
    ) {
        for mut t in &mut cameras {
            let up = t.translation.normalize();
            let yaw = Quat::from_axis_angle(up, -motion.delta.x * PER_PIXEL);
            let right = t.right().as_vec3();
            let pitch = Quat::from_axis_angle(right, -motion.delta.y * PER_PIXEL);
            t.rotation = (yaw * pitch * t.rotation).normalize();
        }
    }

    /// What the input systems do at the top of a frame: last frame's edges
    /// cleared, held buttons kept.
    fn clear_edges(mut k: ResMut<ButtonInput<KeyCode>>, mut m: ResMut<ButtonInput<MouseButton>>) {
        k.clear();
        m.clear();
    }

    fn fields() -> Vec3 {
        super::super::spawn_direction(&super::super::Launch::parse(&[
            "--walk".into(),
            "--spawn".into(),
            "fields".into(),
        ]))
    }

    /// A tree on dry, level ground near the fields spawn, and a place to
    /// stand a pace east of it.
    fn tree_and_stand(fine: &PlanetFine, anchor: Vec3) -> (u32, Vec3, Vec3) {
        fine.set
            .finest_records()
            .iter()
            .filter(|r| {
                pbd_core::flora::grows_tree(
                    &pbd_app::planet::terrain_config().trees,
                    r.spare[0],
                    r.metadata[1],
                )
            })
            .filter(|r| r.direction_height[3] > 2.0)
            .filter_map(|r| {
                let d = Vec3::from_slice(&r.direction_height[..3]).normalize();
                let base = d * (planet_radius() + r.direction_height[3]);
                let east = Vec3::Y.cross(d).normalize();
                let stand_d = (base + east * 1.7).normalize();
                let h = surface_height(stand_d);
                ((h - r.direction_height[3]).abs() < 0.3).then(|| {
                    (
                        r.key(),
                        base,
                        stand_d * (planet_radius() + h),
                        d.distance(anchor),
                    )
                })
            })
            .min_by(|a, b| a.3.total_cmp(&b.3))
            .map(|(k, base, stand, _)| (k, base, stand))
            .expect("a tree near the spawn")
    }

    /// `step-videos` 5.1's verify: a short showcase's chop and craft go
    /// through the player's input path - the bot's held button on the
    /// trunk through `dig_and_place`, its I, drop-down and CRAFT through
    /// the pack's own systems - and land in the save.
    #[test]
    fn a_short_showcases_chop_and_craft_land_in_the_save() {
        let anchor = fields();
        let (fine, contact) = pbd_app::planet::test_ground(anchor);
        let (tree, base, stand) = tree_and_stand(&fine, anchor);
        let up = stand.normalize();
        let file = file::parse(
            r#"(
                goal: "Goal: a log, and planks from it",
                shots: [
                    (caption: "Chop", max_s: 40.0, acts: [Chop(Have("log", 1))]),
                    (caption: "Craft", max_s: 40.0, acts: [Craft("planks", 1)]),
                ],
            )"#,
        )
        .unwrap();
        let (recipes, _) = pbd_app::config::recipe_book();
        let hand: Vec<String> = recipes.0.at("hand").map(|r| r.code.clone()).collect();
        let mut save = WorldSave::memory_only();
        let hotbar = super::super::slots::Hotbar::restore(&mut save);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .insert_resource(fine)
            .insert_resource(contact)
            .insert_resource(save)
            .insert_resource(hotbar)
            .insert_resource(recipes)
            .insert_resource(Player::new("test".into(), file, None))
            .insert_resource(pbd_app::walking::WalkingReadout {
                active: true,
                captured: true,
                ..default()
            })
            .insert_resource(pbd_app::sky::Sun::default())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Tally>()
            .init_resource::<PendingClick>()
            // The bot-takeover key reads the keyboard's own events.
            .add_message::<bevy::input::keyboard::KeyboardInput>()
            // The showcase reads the furniture in reach (`Furniture`).
            .init_resource::<crate::desktop::furniture::Pieces>()
            .init_resource::<crate::desktop::furniture::Sitting>()
            .init_resource::<crate::desktop::furniture::StoreView>()
            .init_resource::<Aim>()
            .init_resource::<digging::Mining>()
            .init_resource::<digging::SiteDig>()
            .init_resource::<Screen>()
            .init_resource::<pbd_app::planet::NearField>()
            .init_resource::<pbd_app::fish::ToolSlot>()
            .init_resource::<pbd_app::drops::Drops>()
            .init_resource::<pbd_app::config::DigConfig>()
            .init_resource::<pbd_app::config::FarmConfig>()
            .init_resource::<pbd_app::config::GatherConfig>()
            .init_resource::<pbd_app::config::HusbandryConfig>()
            .init_resource::<pbd_app::config::FaunaConfig>()
            .init_resource::<pbd_app::missions::Missions>()
            .init_resource::<pbd_app::missions::MissionChain>()
            .init_resource::<super::super::equipment::Picker>()
            .init_resource::<super::super::farm::FarmNote>()
            .init_resource::<super::super::farm::StationAt>()
            .init_resource::<super::super::craft::CraftPick>()
            .init_resource::<pbd_app::missions::RecipeLocks>()
            .add_message::<MouseWheel>()
            .add_message::<pbd_app::missions::Did>()
            .add_message::<pbd_app::hotbar::Gained>()
            .add_message::<pbd_app::hotbar::Planted>()
            .add_message::<pbd_app::husbandry::Deed>()
            .add_message::<pbd_app::kitchen::Cooked>()
            .add_message::<pbd_app::kitchen::Ate>()
            .add_message::<pbd_app::kitchen::Munched>()
            .add_systems(First, clear_edges)
            .add_systems(
                PreUpdate,
                (tally, drive, press_controls, super::super::pack::open).chain(),
            )
            .add_systems(
                Update,
                (
                    look,
                    pbd_app::sky::run_clock,
                    digging::dig_and_place,
                    super::super::craft::press,
                    super::super::craft::collect_hands,
                )
                    .chain(),
            );
        let eye = stand + up * pbd_app::walking::EYE_HEIGHT;
        let toward = tangent(base - stand, up).normalize();
        app.world_mut()
            .spawn((pbd_app::walking::Walker, Position(stand)));
        app.world_mut().spawn((
            pbd_app::walking::WalkingCamera,
            Camera3d::default(),
            Camera::default(),
            Transform::from_translation(eye).looking_to(toward, up),
        ));
        // The pack's Craft panel: its recipe rows and CRAFT.
        for k in 0..hand.len() {
            app.world_mut()
                .spawn((Interaction::None, Button, super::super::craft::RecipeRow(k)));
        }
        app.world_mut().spawn((
            Interaction::None,
            super::super::craft::CraftButton("hand"),
            pbd_app::ui_kit::Plaque {
                set: pbd_app::ui_kit::Set::Stone,
                focus: false,
                disabled: false,
                latched: false,
                close: false,
            },
        ));
        for _ in 0..60 * 90 {
            app.update();
            let bot = &app.world().resource::<Player>().bot;
            if bot.ended.is_some() || bot.failed {
                break;
            }
        }
        let bot = &app.world().resource::<Player>().bot;
        assert!(!bot.failed, "the showcase stalled");
        assert!(bot.ended.is_some(), "the showcase never ended");
        let save = app.world().resource::<WorldSave>();
        // The chop: the tree's record, written with the log in hand.
        let taken: pbd_core::gather::TreeTaken = save
            .records
            .get(pbd_core::gather::TREE_KIND, u64::from(tree))
            .and_then(|r| r.read())
            .expect("the tree's record is in the save");
        assert_eq!(taken.logs, 1);
        // The craft: the hands' queue in the save, its job collected, and
        // the planks carried.
        assert!(
            save.records
                .get(
                    pbd_core::station::STATION_KIND,
                    pbd_core::station::HAND_RECORD_ID
                )
                .is_some(),
            "the hands' queue is in the save"
        );
        let slots = &app.world().resource::<super::super::slots::Hotbar>().0;
        assert_eq!(carried(slots, "planks"), 4);
        assert_eq!(carried(slots, "log"), 0);
    }
}
