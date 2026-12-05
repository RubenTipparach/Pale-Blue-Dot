//! Track on the planet's cells (`land-transport` design 16 and 17): the
//! chain-of-cells rule, the rail's derived height, the rounded centre line
//! a train runs on, and the record.
//!
//! A track is a chain of cells, each across a side of the one before it.
//! At each cell it goes straight on or bends 60 degrees; bends stand
//! [`RailSettings::bend_gap`] cells apart, so each is rounded by an arc
//! reaching two or three cells to each side.
//!
//! Positions are body-local `f64` metres from the planet's centre; up is
//! the point's own direction, taken before any cast.

use super::RailSettings;
use crate::locale::{Localized, tr};
use crate::records::{Record, Records};
use crate::roads;
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// The record kind a track is stored as, and the schema this build writes.
pub const TRACK_KIND: &str = "rail-track";
pub const TRACK_SCHEMA: u32 = 1;

/// The most cells one track holds.
pub const MAX_CELLS: usize = 4096;

/// A track's record body. Every field has a default, so a body an earlier
/// schema wrote reads under a later build.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackBody {
    /// The index of `cells[0]`: a cell added at the start lowers it, so
    /// every other cell keeps its index and a train's place stays true.
    pub base: i64,
    /// The cells' keys, in order along the track.
    pub cells: Vec<u32>,
    /// Each cell's ground over the sea when it was laid, m.
    pub tops: Vec<f32>,
    /// The last cell is across a side of the first: a loop.
    pub closed: bool,
    /// Taken up whole: the record is kept, the track is not in the world.
    pub gone: bool,
}

/// A track in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: u64,
    pub base: i64,
    pub cells: Vec<u32>,
    pub tops: Vec<f32>,
    pub closed: bool,
}

/// Why a cell of track cannot be laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No cell there, or not across a side of the track's end.
    NotBeside,
    /// The cell holds track already.
    Taken,
    /// One of the twelve pentagons.
    Pentagon,
    /// A turn of more than 60 degrees.
    Sharp,
    /// A bend too soon after another.
    BendTooSoon,
    /// The bed would stand higher than it may.
    BankTooHigh,
    /// The track holds as many cells as one may.
    TooLong,
}

impl Refused {
    /// The line the player reads, `rail.refused.<key>`.
    pub fn text(self) -> Localized {
        match self {
            Refused::NotBeside => tr("rail.refused.not_beside"),
            Refused::Taken => tr("rail.refused.taken"),
            Refused::Pentagon => tr("rail.refused.pentagon"),
            Refused::Sharp => tr("rail.refused.sharp"),
            Refused::BendTooSoon => tr("rail.refused.bend_too_soon"),
            Refused::BankTooHigh => tr("rail.refused.bank_too_high"),
            Refused::TooLong => tr("rail.refused.too_long"),
        }
    }
}

/// How the line turns at a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Straight,
    /// 60 degrees to the left, seen from above.
    Left,
    Right,
    Sharp,
}

fn centre(key: u32) -> Option<DVec3> {
    roads::centre(key).map(|c| c.as_dvec3().normalize())
}

/// How a line through `prev`, `at` and `next` turns at `at`: straight
/// within 30 degrees, a bend within 90, else sharp. `None` for a key no
/// cell has.
pub fn turn(prev: u32, at: u32, next: u32) -> Option<Turn> {
    let (a, b, c) = (centre(prev)?, centre(at)?, centre(next)?);
    let flat = |v: DVec3| (v - b * v.dot(b)).try_normalize();
    let (i, o) = (flat(b - a)?, flat(c - b)?);
    let cos = i.dot(o);
    let left = i.cross(o).dot(b) > 0.0;
    Some(if cos > 30f64.to_radians().cos() {
        Turn::Straight
    } else if cos > 0.0 {
        if left { Turn::Left } else { Turn::Right }
    } else {
        Turn::Sharp
    })
}

/// The cell straight on from `at`, coming from `prev`: the neighbour whose
/// centre lies nearest the heading. `None` at a pentagon or a bad key.
pub fn straight_on(prev: u32, at: u32) -> Option<u32> {
    let near = roads::neighbours(at);
    if near.len() != 6 {
        return None;
    }
    near.into_iter()
        .find(|&n| n != prev && turn(prev, at, n) == Some(Turn::Straight))
}

/// The cell a 60 degree bend to the `left` (or right) leads to.
pub fn bend_to(prev: u32, at: u32, left: bool) -> Option<u32> {
    let want = if left { Turn::Left } else { Turn::Right };
    roads::neighbours(at)
        .into_iter()
        .find(|&n| n != prev && turn(prev, at, n) == Some(want))
}

impl Track {
    /// A new track of one cell.
    pub fn start(id: u64, cell: u32, top_m: f32) -> Result<Track, Refused> {
        match roads::neighbours(cell).len() {
            6 => Ok(Track {
                id,
                base: 0,
                cells: vec![cell],
                tops: vec![top_m],
                closed: false,
            }),
            5 => Err(Refused::Pentagon),
            _ => Err(Refused::NotBeside),
        }
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// The index of its last cell.
    pub fn last_index(&self) -> i64 {
        self.base + self.cells.len() as i64 - 1
    }

    /// The place of a cell on it, as an index.
    pub fn index_of(&self, cell: u32) -> Option<i64> {
        self.cells
            .iter()
            .position(|&c| c == cell)
            .map(|k| self.base + k as i64)
    }

    /// Whether `cell` is across a side of its first cell, its last, or
    /// neither: `Some(true)` for the end. An open track only.
    pub fn end_beside(&self, cell: u32) -> Option<bool> {
        if self.closed || self.cells.is_empty() {
            return None;
        }
        let beside = |of: u32| roads::neighbours(of).contains(&cell);
        if beside(*self.cells.last()?) {
            Some(true)
        } else if beside(self.cells[0]) {
            Some(false)
        } else {
            None
        }
    }

    /// How the line turns at each cell, by place in `cells`: `None` at an
    /// open track's two ends.
    fn turns(&self) -> Vec<Option<Turn>> {
        let n = self.cells.len();
        (0..n)
            .map(|k| {
                let (p, q) = if self.closed && n >= 3 {
                    ((k + n - 1) % n, (k + 1) % n)
                } else if k == 0 || k + 1 == n {
                    return None;
                } else {
                    (k - 1, k + 1)
                };
                turn(self.cells[p], self.cells[k], self.cells[q])
            })
            .collect()
    }

    /// The rules a chain must keep (design 16 and 17).
    pub fn check(&self, s: &RailSettings) -> Result<(), Refused> {
        let n = self.cells.len();
        if n > MAX_CELLS {
            return Err(Refused::TooLong);
        }
        for (k, &c) in self.cells.iter().enumerate() {
            match roads::neighbours(c).len() {
                6 => {}
                5 => return Err(Refused::Pentagon),
                _ => return Err(Refused::NotBeside),
            }
            if self.cells[..k].contains(&c) {
                return Err(Refused::Taken);
            }
            if k > 0 && !roads::neighbours(self.cells[k - 1]).contains(&c) {
                return Err(Refused::NotBeside);
            }
        }
        if self.closed && (n < 6 || !roads::neighbours(self.cells[n - 1]).contains(&self.cells[0]))
        {
            return Err(Refused::NotBeside);
        }
        let turns = self.turns();
        if turns.contains(&Some(Turn::Sharp)) {
            return Err(Refused::Sharp);
        }
        let bends: Vec<usize> = (0..n)
            .filter(|&k| matches!(turns[k], Some(Turn::Left | Turn::Right)))
            .collect();
        let gap = s.bend_gap as usize;
        for w in bends.windows(2) {
            if w[1] - w[0] < gap {
                return Err(Refused::BendTooSoon);
            }
        }
        if self.closed && bends.len() >= 2 && bends[0] + n - bends[bends.len() - 1] < gap {
            return Err(Refused::BendTooSoon);
        }
        let rail = self.rail_heights(s);
        if rail
            .iter()
            .zip(&self.tops)
            .any(|(h, t)| h - f64::from(*t) > f64::from(s.max_bank_m) + 1e-6)
        {
            return Err(Refused::BankTooHigh);
        }
        Ok(())
    }

    /// The track with `cell` laid at its end (or its start), if the rules
    /// allow; laid onto its own other end, a loop closed.
    pub fn extended(
        &self,
        s: &RailSettings,
        cell: u32,
        top_m: f32,
        at_end: bool,
    ) -> Result<Track, Refused> {
        if self.closed {
            return Err(Refused::NotBeside);
        }
        let mut next = self.clone();
        let other_end = if at_end {
            self.cells[0]
        } else {
            *self.cells.last().ok_or(Refused::NotBeside)?
        };
        if cell == other_end && self.cells.len() >= 6 {
            next.closed = true;
        } else if at_end {
            next.cells.push(cell);
            next.tops.push(top_m);
        } else {
            next.cells.insert(0, cell);
            next.tops.insert(0, top_m);
            next.base -= 1;
        }
        next.check(s)?;
        Ok(next)
    }

    /// The track with its end cell (or its start) taken up; a loop is
    /// opened instead, at its join. `None` when that leaves nothing.
    pub fn shortened(&self, at_end: bool) -> Option<Track> {
        let mut next = self.clone();
        if next.closed {
            next.closed = false;
            return Some(next);
        }
        if next.cells.len() <= 1 {
            return None;
        }
        if at_end {
            next.cells.pop();
            next.tops.pop();
        } else {
            next.cells.remove(0);
            next.tops.remove(0);
            next.base += 1;
        }
        Some(next)
    }

    /// Which ends of this track and of `other` are across a side of each
    /// other, each `true` for a last cell (design 28). Open tracks only.
    pub fn meets(&self, other: &Track) -> Vec<(bool, bool)> {
        let mut out = Vec::new();
        if self.closed || other.closed || self.cells.is_empty() || other.cells.is_empty() {
            return out;
        }
        let end = |t: &Track, last: bool| {
            if last {
                t.cells[t.cells.len() - 1]
            } else {
                t.cells[0]
            }
        };
        for mine in [true, false] {
            for theirs in [false, true] {
                if roads::neighbours(end(self, mine)).contains(&end(other, theirs))
                    && !out.contains(&(mine, theirs))
                {
                    out.push((mine, theirs));
                }
            }
        }
        out
    }

    /// This track and `other` as one, where their ends meet (design 28):
    /// this one's id, its cells' indices unmoved, the other's cells added
    /// at the meeting end and turned round if they ran the other way.
    /// Refused as a lay is when the one chain breaks a rule, and
    /// `NotBeside` when no ends meet.
    pub fn joined(&self, other: &Track, s: &RailSettings) -> Result<Track, Refused> {
        let mut refused = Refused::NotBeside;
        for (mine, theirs) in self.meets(other) {
            // The other's cells in the order they continue this track.
            let turned = mine == theirs;
            let order = |v: &[u32]| -> Vec<u32> {
                if turned {
                    v.iter().rev().copied().collect()
                } else {
                    v.to_vec()
                }
            };
            let tops: Vec<f32> = if turned {
                other.tops.iter().rev().copied().collect()
            } else {
                other.tops.clone()
            };
            let mut next = self.clone();
            if mine {
                next.cells.extend(order(&other.cells));
                next.tops.extend(tops);
            } else {
                next.cells = [order(&other.cells), self.cells.clone()].concat();
                next.tops = [tops, self.tops.clone()].concat();
                next.base -= other.cells.len() as i64;
            }
            match next.check(s) {
                Ok(()) => return Ok(next),
                Err(why) => refused = why,
            }
        }
        Err(refused)
    }

    /// How high the bed's banks stand at cell `k`, m: the rail there over
    /// the lowest ground its foot is on, the cell's own or a cell's across
    /// a side that holds no track (design 36). `top_of` gives a cell's
    /// ground over the sea, m.
    pub fn bank_at(&self, s: &RailSettings, k: usize, top_of: &dyn Fn(u32) -> Option<f32>) -> f64 {
        let rail = self.rail_heights(s);
        rail[k] - f64::from(self.foot_ground(k, top_of))
    }

    /// The lowest ground the bed's foot is on at cell `k`, over the sea, m.
    pub fn foot_ground(&self, k: usize, top_of: &dyn Fn(u32) -> Option<f32>) -> f32 {
        roads::neighbours(self.cells[k])
            .into_iter()
            .filter(|c| !self.cells.contains(c))
            .filter_map(top_of)
            .fold(self.tops[k], f32::min)
    }

    /// The rail's height over the sea at each cell, m (design 17): the
    /// lowest line nowhere under the ground and nowhere steeper than a
    /// layer over `grade_cells` cells.
    pub fn rail_heights(&self, s: &RailSettings) -> Vec<f64> {
        let n = self.tops.len();
        let g = 1.0 / f64::from(s.grade_cells);
        let mut h: Vec<f64> = self.tops.iter().map(|t| f64::from(*t)).collect();
        let rounds = if self.closed { 2 } else { 1 };
        for _ in 0..rounds {
            for k in 0..n {
                let p = if k > 0 {
                    k - 1
                } else if self.closed {
                    n - 1
                } else {
                    continue;
                };
                h[k] = h[k].max(h[p] - g);
            }
            for k in (0..n).rev() {
                let q = if k + 1 < n {
                    k + 1
                } else if self.closed {
                    0
                } else {
                    continue;
                };
                h[k] = h[k].max(h[q] - g);
            }
        }
        h
    }

    pub fn body(&self) -> TrackBody {
        TrackBody {
            base: self.base,
            cells: self.cells.clone(),
            tops: self.tops.clone(),
            closed: self.closed,
            gone: false,
        }
    }

    pub fn record(&self) -> Record {
        Record::of(TRACK_KIND, self.id, TRACK_SCHEMA, &self.body())
    }

    /// The record of a track taken up whole: kept, marked gone.
    pub fn gone_record(&self) -> Record {
        let mut body = self.body();
        body.gone = true;
        Record::of(TRACK_KIND, self.id, TRACK_SCHEMA, &body)
    }

    /// A track back from its record body, or `None` for one that cannot be.
    pub fn from_body(id: u64, body: &TrackBody) -> Option<Track> {
        let whole = !body.cells.is_empty()
            && body.cells.len() == body.tops.len()
            && body.cells.len() <= MAX_CELLS
            && body.tops.iter().all(|t| t.is_finite())
            && body.cells.iter().all(|&c| roads::centre(c).is_some());
        whole.then(|| Track {
            id,
            base: body.base,
            cells: body.cells.clone(),
            tops: body.tops.clone(),
            closed: body.closed,
        })
    }
}

/// Every track in the world; a record this build cannot read is left in
/// the save as it was.
///
/// A join writes the joined track and then marks the other gone (design
/// 28). Should the game stop between the two, the other's cells are in two
/// tracks: a track whose cells all lie in a longer one (the lower id on a
/// tie) is not in the world, so no rail is drawn twice.
pub fn tracks(records: &Records) -> Vec<Track> {
    let mut all: Vec<Track> = records
        .of_kind(TRACK_KIND)
        .filter(|r| r.schema == TRACK_SCHEMA)
        .filter_map(|r| {
            let body: TrackBody = r.read()?;
            (!body.gone).then(|| Track::from_body(r.id, &body))?
        })
        .collect();
    all.sort_by(|a, b| b.cells.len().cmp(&a.cells.len()).then(a.id.cmp(&b.id)));
    let mut kept: Vec<Track> = Vec::new();
    for t in all {
        let inside = kept
            .iter()
            .any(|k| t.cells.iter().all(|c| k.cells.contains(c)));
        if !inside {
            kept.push(t);
        }
    }
    kept.sort_by_key(|t| t.id);
    kept
}

/// The place and facing on `new` of the place `u`, facing `facing`, on
/// `old`, where `new` holds the cells of `old` there (design 28): `None`
/// where it does not.
pub fn rehomed(old: &Track, new: &Track, u: f64, facing: f64) -> Option<(f64, f64)> {
    let n = old.cells.len();
    if n == 0 || !u.is_finite() {
        return None;
    }
    let rel = (u - old.base as f64).clamp(0.0, (n - 1) as f64);
    let i = (rel.floor() as usize).min(n - 1);
    let frac = rel - i as f64;
    let a = new.index_of(old.cells[i])?;
    // Whether `new` runs the way `old` does there, by the cell next along.
    let dir = if n == 1 {
        1.0
    } else {
        let (j, step) = if i + 1 < n { (i + 1, 1) } else { (i - 1, -1) };
        let d = new.index_of(old.cells[j])? - a;
        let wrap = -step * (new.cells.len() as i64 - 1);
        if d == step || (new.closed && d == wrap) {
            1.0
        } else if d == -step || (new.closed && d == -wrap) {
            -1.0
        } else {
            return None;
        }
    };
    Some((a as f64 + dir * frac, facing * dir))
}

/// Where a train whose record names `track` stands among the `live`
/// tracks: on that track if it is one of them, else on the live track that
/// holds the cell under it, by the cells of the record it names (gone, or
/// wholly inside a longer track). The track's id, the place and the facing.
pub fn home_of(
    records: &Records,
    live: &[Track],
    track: u64,
    u: f64,
    facing: f64,
) -> Option<(u64, f64, f64)> {
    if live.iter().any(|t| t.id == track) {
        return Some((track, u, facing));
    }
    let record = records.get(TRACK_KIND, track)?;
    if record.schema != TRACK_SCHEMA {
        return None;
    }
    let old = Track::from_body(track, &record.read::<TrackBody>()?)?;
    live.iter().find_map(|new| {
        let (u, facing) = rehomed(&old, new, u, facing)?;
        Some((new.id, u, facing))
    })
}

/// The next track's id: one past every id the records have held.
pub fn next_track_id(records: &Records) -> u64 {
    records
        .of_kind(TRACK_KIND)
        .map(|r| r.id + 1)
        .max()
        .unwrap_or(1)
}

// ---- The centre line -------------------------------------------------------

/// A track's centre line at the rail's running height: points a train's
/// axles stand on, with each point's place `u` (a cell index with a
/// fraction) and its distance along the line, m.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub points: Vec<DVec3>,
    pub u: Vec<f64>,
    pub s: Vec<f64>,
    pub closed: bool,
}

/// Points an arc is drawn with.
const ARC_STEPS: usize = 12;

/// The part of a line between two places, its ends cut on them.
fn cut(line: &[(DVec3, f64)], from: f64, to: f64) -> Vec<(DVec3, f64)> {
    let at = |u: f64| -> Option<(DVec3, f64)> {
        let k = line
            .partition_point(|l| l.1 <= u)
            .clamp(1, line.len().max(2) - 1);
        let (a, b) = (line.get(k - 1)?, line.get(k)?);
        let f = if b.1 > a.1 {
            (u - a.1) / (b.1 - a.1)
        } else {
            0.0
        };
        Some((a.0.lerp(b.0, f), u))
    };
    let mut out = Vec::new();
    out.extend(at(from));
    out.extend(
        line.iter()
            .filter(|l| l.1 > from + 1e-9 && l.1 < to - 1e-9)
            .copied(),
    );
    out.extend(at(to));
    out
}

impl Line {
    /// The line of `track` on a planet whose sea stands `sea_radius_m` from
    /// its centre. A loop's line ends where it began, a whole turn on.
    pub fn of(track: &Track, s: &RailSettings, sea_radius_m: f64) -> Line {
        let n = track.cells.len();
        let heights = track.rail_heights(s);
        let flat: Vec<DVec3> = track
            .cells
            .iter()
            .map(|&c| centre(c).unwrap_or(DVec3::Y) * sea_radius_m)
            .collect();
        let turns = track.turns();
        let bends: Vec<usize> = (0..n)
            .filter(|&k| matches!(turns[k], Some(Turn::Left | Turn::Right)))
            .collect();
        // How far each bend's arc reaches, cells: half the way to the next
        // bend, the way to an open end, never more than `max_fillet`.
        let reach = |k: usize| -> usize {
            let mut most = s.max_fillet as usize;
            for &b in &bends {
                if b == k {
                    continue;
                }
                let apart = if track.closed {
                    let d = b.abs_diff(k);
                    d.min(n - d)
                } else {
                    b.abs_diff(k)
                };
                most = most.min(apart / 2);
            }
            if !track.closed {
                most = most.min(k).min(n - 1 - k);
            }
            most
        };
        // The flat line: (point, place), place counted in cells from the
        // first cell. A loop is laid a little past both ends of a turn,
        // so an arc over the join is whole, then cut to one turn.
        let n_i = n as i64;
        let pad = 2 * i64::from(s.max_fillet) + 1;
        let (lo, hi) = if track.closed {
            (-pad, n_i + pad)
        } else {
            (0, n_i - 1)
        };
        let at = |k: i64| flat[k.rem_euclid(n_i) as usize];
        let mut line: Vec<(DVec3, f64)> = Vec::new();
        for k in lo..=hi {
            let cell = k.rem_euclid(n_i) as usize;
            let r = if bends.contains(&cell) {
                reach(cell) as i64
            } else {
                0
            };
            if r == 0 || k - r < lo || k + r > hi {
                if line.last().is_none_or(|l| k as f64 > l.1 + 1e-9) {
                    line.push((at(k), k as f64));
                }
                continue;
            }
            // Tangent points on the legs, the same distance from the bend.
            let c = at(k);
            let (a, b) = (at(k - r), at(k + r));
            let (la, lb) = ((a - c).length(), (b - c).length());
            let t = la.min(lb);
            let (ua, ub) = ((a - c) / la, (b - c) / lb);
            let (pa, pb) = (c + ua * t, c + ub * t);
            let half = ua.dot(ub).clamp(-1.0, 1.0).acos() * 0.5;
            let bis = (ua + ub).try_normalize().unwrap_or(ua);
            let radius = t * half.tan();
            let o = c + bis * (t / half.cos());
            let (va, vb) = ((pa - o) / radius, (pb - o) / radius);
            let sweep = va.dot(vb).clamp(-1.0, 1.0).acos();
            let start_u = k as f64 - r as f64 * (t / la);
            let end_u = k as f64 + r as f64 * (t / lb);
            // Drop what the straight run already laid past the arc's start.
            while line.last().is_some_and(|l| l.1 > start_u - 1e-9) {
                line.pop();
            }
            for j in 0..=ARC_STEPS {
                let f = j as f64 / ARC_STEPS as f64;
                let p = if sweep < 1e-9 {
                    pa.lerp(pb, f)
                } else {
                    let w = (va * ((1.0 - f) * sweep).sin() + vb * (f * sweep).sin()) / sweep.sin();
                    o + w * radius
                };
                line.push((p, start_u + (end_u - start_u) * f));
            }
        }
        if track.closed {
            line = cut(&line, 0.0, n as f64);
        }
        // Heights: the rail's, between the cells' own.
        let height = |place: f64| -> f64 {
            let lo = place.floor();
            let f = place - lo;
            let (i, j) = (lo as usize % n, (lo as usize + 1) % n);
            let (hi, hj) = (
                heights[i],
                if lo as usize + 1 < n || track.closed {
                    heights[j]
                } else {
                    heights[i]
                },
            );
            hi + (hj - hi) * f
        };
        let mut out = Line {
            points: Vec::with_capacity(line.len()),
            u: Vec::with_capacity(line.len()),
            s: Vec::with_capacity(line.len()),
            closed: track.closed,
        };
        let mut run = 0.0;
        for (p, place) in line {
            let stood = p.normalize() * (sea_radius_m + height(place) + f64::from(s.rail_over_m));
            if let Some(prev) = out.points.last() {
                let step = stood.distance(*prev);
                if step < 1e-6 {
                    continue;
                }
                run += step;
            }
            out.points.push(stood);
            out.u.push(place + track.base as f64);
            out.s.push(run);
        }
        out
    }

    /// Its length, m.
    pub fn length(&self) -> f64 {
        self.s.last().copied().unwrap_or(0.0)
    }

    /// A distance brought onto the line: wrapped round a loop, held between
    /// an open track's ends.
    pub fn on(&self, s: f64) -> f64 {
        let len = self.length();
        if len <= 0.0 {
            0.0
        } else if self.closed {
            s.rem_euclid(len)
        } else {
            s.clamp(0.0, len)
        }
    }

    fn segment(&self, s: f64) -> (usize, f64) {
        let s = self.on(s);
        let k = self
            .s
            .partition_point(|&v| v <= s)
            .clamp(1, self.s.len().max(2) - 1);
        let (a, b) = (self.s[k - 1], self.s[k]);
        (k - 1, if b > a { (s - a) / (b - a) } else { 0.0 })
    }

    /// The point `s` metres along it and the unit tangent there, toward
    /// rising `s`.
    pub fn at(&self, s: f64) -> (DVec3, DVec3) {
        if self.points.len() < 2 {
            let p = self.points.first().copied().unwrap_or(DVec3::Y);
            return (p, p.normalize().any_orthonormal_vector());
        }
        let (k, f) = self.segment(s);
        let (a, b) = (self.points[k], self.points[k + 1]);
        (a.lerp(b, f), (b - a).normalize_or(DVec3::X))
    }

    /// The place `u` of a distance along it.
    pub fn u_of(&self, s: f64) -> f64 {
        if self.points.len() < 2 {
            return self.u.first().copied().unwrap_or(0.0);
        }
        let (k, f) = self.segment(s);
        self.u[k] + (self.u[k + 1] - self.u[k]) * f
    }

    /// The distance along it of a place `u`: the nearest end for a place
    /// off an open track.
    pub fn s_of(&self, u: f64) -> f64 {
        if self.points.len() < 2 {
            return 0.0;
        }
        let k = self
            .u
            .partition_point(|&v| v <= u)
            .clamp(1, self.u.len() - 1);
        let (a, b) = (self.u[k - 1], self.u[k]);
        let f = if b > a {
            ((u - a) / (b - a)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.s[k - 1] + (self.s[k] - self.s[k - 1]) * f
    }

    /// The distance along it nearest a body-local point, and how far the
    /// point is from the line there, m.
    pub fn nearest(&self, point: DVec3) -> (f64, f64) {
        let mut best = (0.0, f64::MAX);
        for k in 0..self.points.len().saturating_sub(1) {
            let (a, b) = (self.points[k], self.points[k + 1]);
            let ab = b - a;
            let f = ((point - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            let d = point.distance(a + ab * f);
            if d < best.1 {
                best = (self.s[k] + (self.s[k + 1] - self.s[k]) * f, d);
            }
        }
        if self.points.len() == 1 {
            best = (0.0, point.distance(self.points[0]));
        }
        best
    }
}
