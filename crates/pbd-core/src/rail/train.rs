//! Trains (`land-transport` design 19 and 20): the cars and the train as
//! records, the kinematic step along a track's line, coupling and
//! uncoupling, and the engine's tender by the one fuel rule
//! ([`crate::steam::Tender`]).
//!
//! A train's place is `u`, its front's place on its track (a cell index
//! with a fraction), and `facing`, which way its front looks along the
//! track. Its cars follow in order behind the front. Everything is worked
//! in distance along the track's [`Line`], body-local `f64`.

use super::RailSettings;
use super::track::Line;
use crate::locale::{Localized, tr};
use crate::records::{Record, Records};
use crate::steam::Tender;
use crate::vehicle::record::PLANET_FRAME;
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// The record kind a train is stored as, its cars in it: a wagon left in
/// a siding is a train of one car.
pub const TRAIN_KIND: &str = "train";
pub const TRAIN_SCHEMA: u32 = 1;

/// A cell's width, m: the gold standard's mean (CLAUDE.md).
const CELL_M: f64 = 2.833;

/// The three cars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CarKind {
    TankEngine,
    Coach,
    #[default]
    Wagon,
}

impl CarKind {
    pub const ALL: [CarKind; 3] = [CarKind::TankEngine, CarKind::Coach, CarKind::Wagon];

    /// The good it is carried as, and the recipe that makes it.
    pub fn code(self) -> &'static str {
        match self {
            CarKind::TankEngine => "tank-engine",
            CarKind::Coach => "coach",
            CarKind::Wagon => "wagon",
        }
    }

    pub fn of_code(code: &str) -> Option<CarKind> {
        CarKind::ALL.into_iter().find(|k| k.code() == code)
    }

    /// Its part in the baked models (`rail_props.ron`).
    pub fn model(self) -> &'static str {
        match self {
            CarKind::TankEngine => "rail_engine",
            CarKind::Coach => "rail_coach",
            CarKind::Wagon => "rail_wagon",
        }
    }

    /// Its name.
    pub fn name(self) -> Localized {
        match self {
            CarKind::TankEngine => tr("rail.car.tank_engine"),
            CarKind::Coach => tr("rail.car.coach"),
            CarKind::Wagon => tr("rail.car.wagon"),
        }
    }

    pub fn spec(self, s: &RailSettings) -> super::CarSpec {
        match self {
            CarKind::TankEngine => s.engine,
            CarKind::Coach => s.coach,
            CarKind::Wagon => s.wagon,
        }
    }
}

/// A car as its train's record holds it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CarEntry {
    pub id: u64,
    pub kind: CarKind,
    /// Turned end for end in its train.
    pub flipped: bool,
    /// An engine's fire and water.
    pub tender: Option<Tender>,
}

/// A train's record body: `rec @p train <id> 1 (...)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrainBody {
    /// The frame its track is in.
    pub frame: String,
    pub track: u64,
    /// Its front's place on the track.
    pub u: f64,
    /// 1 when its front looks toward the track's end, -1 toward its start.
    pub facing: i8,
    /// Its cars from the front.
    pub cars: Vec<CarEntry>,
    /// Every car taken up or coupled into another train.
    pub gone: bool,
}

impl Default for TrainBody {
    fn default() -> Self {
        Self {
            frame: PLANET_FRAME.into(),
            track: 0,
            u: 0.0,
            facing: 1,
            cars: Vec::new(),
            gone: false,
        }
    }
}

/// A car in a train.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    /// Stable for the car's life; shared with the fleet's ids, so its hold
    /// is `hold <id>`.
    pub id: u64,
    pub kind: CarKind,
    /// Turned end for end in its train.
    pub flipped: bool,
    pub tender: Option<Tender>,
}

impl Car {
    pub fn new(id: u64, kind: CarKind) -> Car {
        Car {
            id,
            kind,
            flipped: false,
            tender: (kind == CarKind::TankEngine).then(Tender::default),
        }
    }
}

/// A train in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Train {
    pub id: u64,
    pub track: u64,
    pub u: f64,
    /// 1.0 or -1.0.
    pub facing: f64,
    pub cars: Vec<Car>,
    /// Along its facing, m/s. Not saved: a loaded train is standing.
    pub speed: f64,
    /// How far it has run, m, signed along its facing: what its wheels'
    /// turn is worked from. Not saved.
    pub run_m: f64,
}

/// Where a car stands: its middle on the rail, the way its own front
/// looks, and its up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarPose {
    pub at: DVec3,
    pub forward: DVec3,
    pub up: DVec3,
}

/// What a moving train met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Met {
    /// An open track's end.
    Buffer,
    /// A standing train, by id: they couple.
    Train(u64),
}

/// One step's outcome.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stepped {
    /// Metres moved, never negative.
    pub moved_m: f64,
    pub met: Option<Met>,
}

/// Why a car cannot be set on a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRoom {
    /// The track is shorter than the car.
    Short,
    /// Another car stands there.
    Taken,
}

impl NoRoom {
    pub fn text(self) -> Localized {
        match self {
            NoRoom::Short => tr("rail.refused.short"),
            NoRoom::Taken => tr("rail.refused.car_there"),
        }
    }
}

/// Why a shovel stroke put nothing in the firebox (design 27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoStroke {
    /// No freight car is coupled next to the engine.
    NoCart,
    /// None next to it holds a fuel.
    NoFuel,
    /// The firebox takes no more.
    Full,
}

impl NoStroke {
    pub fn text(self) -> Localized {
        match self {
            NoStroke::NoCart => tr("rail.needs_coal_cart"),
            NoStroke::NoFuel => tr("rail.coal_cart_empty"),
            NoStroke::Full => tr("rail.firebox_full"),
        }
    }
}

/// One shovel stroke (design 27): a piece of the first fuel in the first
/// of `carts` that holds one goes into `tender`. The carts are the
/// engine's coal carts' holds, nearest first. Which cart gave it and what
/// it was come back; refused, nothing changes.
pub fn shovel(
    tender: &mut Tender,
    carts: &mut [crate::vehicle::hold::Hold],
    steam: &crate::steam::SteamSettings,
    now_s: f64,
) -> Result<(usize, crate::goods::Good), NoStroke> {
    use crate::inventory::Item;
    if carts.is_empty() {
        return Err(NoStroke::NoCart);
    }
    let found = carts.iter().enumerate().find_map(|(k, hold)| {
        hold.slots.iter().enumerate().find_map(|(slot, stack)| {
            let stack = (*stack)?;
            let Item::Good(good) = stack.item else {
                return None;
            };
            (stack.count > 0 && steam.fuel(good).is_some()).then_some((k, slot, good))
        })
    });
    let Some((k, slot, good)) = found else {
        return Err(NoStroke::NoFuel);
    };
    if !tender.stoke(steam, good, 1, now_s) {
        return Err(NoStroke::Full);
    }
    let stack = carts[k].slots[slot]
        .as_mut()
        .expect("the slot holds the fuel");
    stack.count -= 1;
    if stack.count == 0 {
        carts[k].slots[slot] = None;
    }
    Ok((k, good))
}

impl Train {
    /// A train of one car with its front at `front_s` on `line`.
    pub fn of_car(id: u64, track: u64, car: Car, line: &Line, front_s: f64, facing: f64) -> Train {
        Train {
            id,
            track,
            u: line.u_of(front_s),
            facing: if facing < 0.0 { -1.0 } else { 1.0 },
            cars: vec![car],
            speed: 0.0,
            run_m: 0.0,
        }
    }

    /// Over its buffers, m.
    pub fn length(&self, s: &RailSettings) -> f64 {
        let cars: f64 = self
            .cars
            .iter()
            .map(|c| f64::from(c.kind.spec(s).length_m))
            .sum();
        cars + f64::from(s.coupling_m) * self.cars.len().saturating_sub(1) as f64
    }

    /// The stretch of the line it stands on, low then high, m; on a loop
    /// either may lie off the line's own range by less than a turn.
    pub fn stretch(&self, line: &Line, s: &RailSettings) -> (f64, f64) {
        let front = line.s_of(self.u);
        let len = self.length(s);
        if self.facing > 0.0 {
            (front - len, front)
        } else {
            (front, front + len)
        }
    }

    /// How far behind its front car `i`'s middle is, m.
    fn behind(&self, i: usize, s: &RailSettings) -> f64 {
        let before: f64 = self.cars[..i]
            .iter()
            .map(|c| f64::from(c.kind.spec(s).length_m) + f64::from(s.coupling_m))
            .sum();
        before + f64::from(self.cars[i].kind.spec(s).length_m) * 0.5
    }

    /// Where car `i` stands: on its two axles, its yaw and pitch from the
    /// line between them (design 3).
    pub fn pose(&self, i: usize, line: &Line, s: &RailSettings) -> CarPose {
        let mid = line.s_of(self.u) - self.facing * self.behind(i, s);
        let half = f64::from(self.cars[i].kind.spec(s).axles_m) * 0.5;
        let (a, _) = line.at(mid + half);
        let (b, tangent) = line.at(mid - half);
        let at = (a + b) * 0.5;
        let along = (a - b).try_normalize().unwrap_or(tangent);
        let turn = if self.cars[i].flipped { -1.0 } else { 1.0 };
        let forward = along * self.facing * turn;
        let out = at.normalize_or(DVec3::Y);
        let side = forward
            .cross(out)
            .normalize_or(out.any_orthonormal_vector());
        CarPose {
            at,
            forward,
            up: side.cross(forward).normalize_or(out),
        }
    }

    /// The car whose middle is nearest a distance along the line, and how
    /// far off it is, m.
    pub fn car_near(&self, line: &Line, s: &RailSettings, at_s: f64) -> Option<(usize, f64)> {
        let front = line.s_of(self.u);
        let len = line.length();
        (0..self.cars.len())
            .map(|i| {
                let mut d = (front - self.facing * self.behind(i, s) - at_s).abs();
                if line.closed && len > 0.0 {
                    d = d.rem_euclid(len);
                    d = d.min(len - d);
                }
                (i, d)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Whether any engine of its has steam at `now_s`.
    pub fn steaming(&self, now_s: f64) -> bool {
        self.cars
            .iter()
            .any(|c| c.tender.is_some_and(|t| t.steaming(now_s)))
    }

    /// Its first engine, by place in the train.
    pub fn engine(&self) -> Option<usize> {
        self.cars.iter().position(|c| c.kind == CarKind::TankEngine)
    }

    /// The freight cars an engine at place `engine` in the train may be
    /// fed from (design 27): the one coupled behind it, then the one ahead.
    pub fn coal_carts(&self, engine: usize) -> Vec<usize> {
        [engine.checked_add(1), engine.checked_sub(1)]
            .into_iter()
            .flatten()
            .filter(|&i| self.cars.get(i).is_some_and(|c| c.kind == CarKind::Wagon))
            .collect()
    }

    /// The most it runs at here, m/s, toward `ahead` (1 its front, -1 its
    /// back): the top speed less each car's drag, less the grade's share
    /// where it climbs.
    pub fn top(&self, line: &Line, s: &RailSettings, ahead: f64) -> f64 {
        let load = (1.0 - f64::from(s.car_drag) * self.cars.len().saturating_sub(1) as f64)
            .max(f64::from(s.min_share));
        let front = line.s_of(self.u);
        let dir = self.facing * ahead;
        let (a, _) = line.at(front - dir);
        let (b, _) = line.at(front + dir);
        let slope = (b.length() - a.length()) / a.distance(b).max(1e-6);
        let steepest = 1.0 / (f64::from(s.grade_cells) * CELL_M);
        // A level line sags a hair between its points: under a twentieth
        // of the steepest grade is level.
        let climb = ((slope / steepest - 0.05) / 0.95).clamp(0.0, 1.0);
        f64::from(s.top_mps) * load * (1.0 - (1.0 - f64::from(s.grade_share)) * climb)
    }

    /// One step of `dt` seconds with the regulator at `regulator` (-1 back
    /// to 1 forward). `others` are the other trains on its track, by id
    /// and stretch. With no steam it rolls to a stand.
    pub fn step(
        &mut self,
        line: &Line,
        s: &RailSettings,
        regulator: f32,
        steaming: bool,
        others: &[(u64, f64, f64)],
        dt: f64,
    ) -> Stepped {
        if !(dt.is_finite() && dt > 0.0) || line.points.len() < 2 {
            return Stepped::default();
        }
        let regulator = f64::from(regulator.clamp(-1.0, 1.0));
        let want = if !steaming || self.engine().is_none() {
            0.0
        } else if regulator >= 0.0 {
            regulator * self.top(line, s, 1.0)
        } else {
            regulator * self.top(line, s, -1.0) * f64::from(s.reverse_share)
        };
        let rate = if !steaming {
            s.coast_mps2
        } else if want.abs() < self.speed.abs() || want * self.speed < 0.0 {
            s.brake_mps2
        } else {
            s.accel_mps2
        };
        let change = f64::from(rate) * dt;
        self.speed += (want - self.speed).clamp(-change, change);
        let mut ds = self.speed * dt * self.facing;
        if ds == 0.0 {
            return Stepped::default();
        }
        let (lo, hi) = self.stretch(line, s);
        let len = line.length();
        let mut met = None;
        // How far it may go before it meets something, m.
        let mut room = f64::MAX;
        if !line.closed {
            let buffer = f64::from(s.buffer_m);
            room = if ds > 0.0 {
                len - buffer - hi
            } else {
                lo - buffer
            };
            if room < ds.abs() {
                met = Some(Met::Buffer);
            }
        }
        for &(id, olo, ohi) in others {
            if id == self.id {
                continue;
            }
            let mut gap = if ds > 0.0 { olo - hi } else { lo - ohi };
            if line.closed && len > 0.0 {
                gap = gap.rem_euclid(len);
                // Touching reads as a whole turn away: it is no gap.
                if len - gap < 0.5 {
                    gap = 0.0;
                }
            } else if gap < -0.5 {
                continue;
            }
            let gap = (gap - f64::from(s.coupling_m)).max(0.0);
            if gap < ds.abs() && gap <= room {
                room = gap;
                met = Some(Met::Train(id));
            }
        }
        if room < ds.abs() {
            ds = ds.signum() * room.max(0.0);
            self.speed = 0.0;
        } else {
            met = None;
        }
        let front = line.s_of(self.u) + ds;
        self.u = line.u_of(front);
        self.run_m += ds * self.facing;
        Stepped {
            moved_m: ds.abs(),
            met,
        }
    }

    /// This train coupled to `other`, which stands beyond one of its ends
    /// on the same track: one train of both, this one's id and facing.
    pub fn coupled(&self, other: &Train, line: &Line, s: &RailSettings) -> Train {
        let (lo, hi) = self.stretch(line, s);
        let (olo, ohi) = other.stretch(line, s);
        let len = line.length();
        let (mut up, mut down) = (olo - hi, lo - ohi);
        if line.closed && len > 0.0 {
            up = up.rem_euclid(len);
            down = down.rem_euclid(len);
        }
        let other_above = if line.closed { up <= down } else { olo >= lo };
        // Each train's cars in order of rising distance along the line.
        let rising = |t: &Train, flip: bool| -> Vec<Car> {
            let mut cars: Vec<Car> = t
                .cars
                .iter()
                .map(|c| Car {
                    flipped: c.flipped != flip,
                    ..*c
                })
                .collect();
            if t.facing > 0.0 {
                cars.reverse();
            }
            cars
        };
        let mine = rising(self, false);
        let theirs = rising(other, other.facing != self.facing);
        let mut cars = if other_above {
            [mine, theirs].concat()
        } else {
            [theirs, mine].concat()
        };
        let other_len = other.length(s) + f64::from(s.coupling_m);
        let front = if self.facing > 0.0 {
            cars.reverse();
            if other_above { hi + other_len } else { hi }
        } else if other_above {
            lo
        } else {
            lo - other_len
        };
        Train {
            id: self.id,
            track: self.track,
            u: line.u_of(front),
            facing: self.facing,
            cars,
            speed: 0.0,
            run_m: self.run_m,
        }
    }

    /// Uncoupled ahead of car `at` (1 to its last): the front part keeps
    /// its id, the rest is train `new_id`, standing where it was.
    pub fn uncoupled(
        &self,
        at: usize,
        new_id: u64,
        line: &Line,
        s: &RailSettings,
    ) -> Option<(Train, Train)> {
        if at == 0 || at >= self.cars.len() {
            return None;
        }
        let mut front = self.clone();
        front.cars.truncate(at);
        front.speed = 0.0;
        let ahead = front.length(s) + f64::from(s.coupling_m);
        let rear = Train {
            id: new_id,
            track: self.track,
            u: line.u_of(line.s_of(self.u) - self.facing * ahead),
            facing: self.facing,
            cars: self.cars[at..].to_vec(),
            speed: 0.0,
            run_m: 0.0,
        };
        Some((front, rear))
    }

    /// The train without its front car (or its last): `None` when that
    /// was its only car. The car taken is returned with it.
    pub fn without_end(&self, front: bool, line: &Line, s: &RailSettings) -> (Option<Train>, Car) {
        let mut rest = self.clone();
        rest.speed = 0.0;
        let car = if front {
            let car = rest.cars.remove(0);
            let gone = f64::from(car.kind.spec(s).length_m) + f64::from(s.coupling_m);
            rest.u = line.u_of(line.s_of(self.u) - self.facing * gone);
            car
        } else {
            rest.cars.pop().expect("a train has a car")
        };
        ((!rest.cars.is_empty()).then_some(rest), car)
    }

    pub fn body(&self) -> TrainBody {
        TrainBody {
            frame: PLANET_FRAME.into(),
            track: self.track,
            u: self.u,
            facing: if self.facing < 0.0 { -1 } else { 1 },
            cars: self
                .cars
                .iter()
                .map(|c| CarEntry {
                    id: c.id,
                    kind: c.kind,
                    flipped: c.flipped,
                    tender: c.tender,
                })
                .collect(),
            gone: false,
        }
    }

    pub fn record(&self) -> Record {
        Record::of(TRAIN_KIND, self.id, TRAIN_SCHEMA, &self.body())
    }

    /// The record of a train that is no more (its cars taken up, or
    /// coupled into another).
    pub fn gone_record(&self) -> Record {
        let mut body = self.body();
        body.gone = true;
        body.cars.clear();
        Record::of(TRAIN_KIND, self.id, TRAIN_SCHEMA, &body)
    }
}

/// A car set on a track at `at_s` along its line: coupled to the train
/// whose end is within reach, else a train of its own (`new_id`), facing
/// `facing`. The trains in `on_track` are those on that track.
#[allow(clippy::too_many_arguments)]
pub fn set_on(
    on_track: &[Train],
    line: &Line,
    s: &RailSettings,
    track: u64,
    car: Car,
    new_id: u64,
    at_s: f64,
    facing: f64,
) -> Result<Train, NoRoom> {
    let len = line.length();
    let car_len = f64::from(car.kind.spec(s).length_m);
    let buffer = if line.closed {
        0.0
    } else {
        f64::from(s.buffer_m)
    };
    if len < car_len + 2.0 * buffer + 0.1 {
        return Err(NoRoom::Short);
    }
    let coupling = f64::from(s.coupling_m);
    let reach = f64::from(s.couple_reach_m);
    let apart = |a: f64, b: f64| -> f64 {
        let d = (a - b).abs();
        if line.closed {
            d.rem_euclid(len).min(len - d.rem_euclid(len))
        } else {
            d
        }
    };
    let clear = |lo: f64, hi: f64, but: Option<u64>| -> bool {
        if !line.closed && (lo < buffer - 1e-6 || hi > len - buffer + 1e-6) {
            return false;
        }
        on_track.iter().filter(|t| Some(t.id) != but).all(|t| {
            let (olo, ohi) = t.stretch(line, s);
            let turns: &[f64] = if line.closed {
                &[-len, 0.0, len]
            } else {
                &[0.0]
            };
            turns
                .iter()
                .all(|k| hi + k <= olo + 1e-6 || lo + k >= ohi - 1e-6)
        })
    };
    // The nearest end of a standing train, within reach.
    let mut near: Option<(f64, &Train, bool)> = None;
    for t in on_track {
        let (lo, hi) = t.stretch(line, s);
        let inside = !line.closed && at_s > lo && at_s < hi;
        for (end, above) in [(hi, true), (lo, false)] {
            let d = apart(end, at_s);
            let within = d <= reach + car_len * 0.5 || inside;
            if within && near.is_none_or(|n| d < n.0) {
                near = Some((d, t, above));
            }
        }
    }
    if let Some((_, t, above)) = near {
        let (lo, hi) = t.stretch(line, s);
        let (nlo, nhi) = if above {
            (hi + coupling, hi + coupling + car_len)
        } else {
            (lo - coupling - car_len, lo - coupling)
        };
        if !clear(nlo, nhi, Some(t.id)) {
            return Err(NoRoom::Taken);
        }
        let single = Train::of_car(new_id, track, car, line, nhi, 1.0);
        return Ok(t.coupled(&single, line, s));
    }
    let mut lo = at_s - car_len * 0.5;
    if !line.closed {
        lo = lo.clamp(buffer, len - buffer - car_len);
    }
    let hi = lo + car_len;
    if !clear(lo, hi, None) {
        return Err(NoRoom::Taken);
    }
    let front = if facing < 0.0 { lo } else { hi };
    Ok(Train::of_car(new_id, track, car, line, front, facing))
}

/// Every train in the world; a record this build cannot read is left in
/// the save as it was.
///
/// Coupling and uncoupling each write two records. Should the game stop
/// between the two, a car is named by two trains: it stays with the one
/// that has more cars (the lower id on a tie), which is the train as it
/// was coupled, and a train left with no car is not in the world.
pub fn trains(records: &Records) -> Vec<Train> {
    let mut all: Vec<Train> = records
        .of_kind(TRAIN_KIND)
        .filter(|r| r.schema == TRAIN_SCHEMA)
        .filter_map(|r| {
            let body: TrainBody = r.read()?;
            if body.gone || body.frame != PLANET_FRAME || !body.u.is_finite() {
                return None;
            }
            let cars: Vec<Car> = body
                .cars
                .iter()
                .map(|c| Car {
                    id: c.id,
                    kind: c.kind,
                    flipped: c.flipped,
                    tender: c.tender,
                })
                .collect();
            (!cars.is_empty()).then_some(Train {
                id: r.id,
                track: body.track,
                u: body.u,
                facing: if body.facing < 0 { -1.0 } else { 1.0 },
                cars,
                speed: 0.0,
                run_m: 0.0,
            })
        })
        .collect();
    // A train whose track was joined into another stands on that one
    // (design 28).
    let live = super::track::tracks(records);
    for t in &mut all {
        if let Some((track, u, facing)) =
            super::track::home_of(records, &live, t.track, t.u, t.facing)
        {
            (t.track, t.u, t.facing) = (track, u, facing);
        }
    }
    all.sort_by(|a, b| b.cars.len().cmp(&a.cars.len()).then(a.id.cmp(&b.id)));
    let mut seen = std::collections::BTreeSet::new();
    all.retain(|t| {
        let fresh = t.cars.iter().all(|c| !seen.contains(&c.id));
        if fresh {
            seen.extend(t.cars.iter().map(|c| c.id));
        }
        fresh
    });
    all.sort_by_key(|t| t.id);
    all
}

/// The highest id any train or car in a record has used, so the fleet's
/// counter never hands it out again.
pub fn highest_id(records: &Records) -> Option<u64> {
    records
        .of_kind(TRAIN_KIND)
        .flat_map(|r| {
            let cars = r
                .read::<TrainBody>()
                .map(|b| b.cars.into_iter().map(|c| c.id).collect::<Vec<_>>())
                .unwrap_or_default();
            cars.into_iter().chain([r.id])
        })
        .max()
}
