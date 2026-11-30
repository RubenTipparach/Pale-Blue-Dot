//! The tools a construction site's pieces are struck with (`hammers` design
//! 0, 2 to 5): the mallet for stone pieces, a hammer of three tiers for wood
//! pieces, how many strokes a piece takes with each, which one carried
//! strikes, and the strike's clock.
//!
//! One rule for single player and the server: the desktop's strike and the
//! server both call these.

use crate::goods::Good;
use crate::inventory::{Item, Slots};
use serde::{Deserialize, Serialize};

/// Which tool a piece is struck with, by its material (design 0, G27): the
/// mallet for stone, a hammer for wood. Each row of `building_costs.ron`
/// names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, Serialize)]
pub enum SiteTool {
    Mallet,
    Hammer,
}

/// A tool that strikes a site's piece: the mallet, or a hammer of a tier.
/// Ordered worst to best within each line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Striker {
    Mallet,
    Stone,
    Bronze,
    Iron,
}

impl Striker {
    pub const ALL: [Striker; 4] = [
        Striker::Mallet,
        Striker::Stone,
        Striker::Bronze,
        Striker::Iron,
    ];

    /// Its good.
    pub fn good(self) -> Good {
        match self {
            Striker::Mallet => Good::MALLET,
            Striker::Stone => Good::STONE_HAMMER,
            Striker::Bronze => Good::BRONZE_HAMMER,
            Striker::Iron => Good::IRON_HAMMER,
        }
    }

    /// The striker a good is, if it is one.
    pub fn of(good: Good) -> Option<Striker> {
        Self::ALL.into_iter().find(|s| s.good() == good)
    }

    /// The line it is in.
    pub fn tool(self) -> SiteTool {
        match self {
            Striker::Mallet => SiteTool::Mallet,
            _ => SiteTool::Hammer,
        }
    }

    /// Its name in the tunables (`hammer_strokes`, `hammer_uses`, the held
    /// stroke's weights).
    pub fn code(self) -> &'static str {
        match self {
            Striker::Mallet => "mallet",
            Striker::Stone => "stone",
            Striker::Bronze => "bronze",
            Striker::Iron => "iron",
        }
    }
}

/// Its tier in the hammer line (design 2): the mallet 0, then stone 1,
/// bronze 2 and iron 3; `None` for a good that strikes nothing.
pub fn hammer_tier(good: Good) -> Option<u8> {
    Striker::of(good).map(|s| s as u8)
}

/// The best tool of `tool`'s line in `carried` that is not broken: the
/// highest tier (design 4). Wear is kept by a good's code, so two of one
/// tier wear alike and the tier alone chooses.
pub fn best_striker(
    tool: SiteTool,
    carried: &Slots,
    broken: impl Fn(Good) -> bool,
) -> Option<Striker> {
    Striker::ALL
        .into_iter()
        .rev()
        .filter(|s| s.tool() == tool)
        .find(|s| carried.count(Item::Good(s.good())) > 0 && !broken(s.good()))
}

/// The best hammer carried (the mallet is not one), not broken.
pub fn best_hammer(carried: &Slots, broken: impl Fn(Good) -> bool) -> Option<Striker> {
    best_striker(SiteTool::Hammer, carried, broken)
}

/// A number per striker, in `building_planner.ron` and `survival.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ByStriker<T> {
    pub mallet: T,
    pub stone: T,
    pub bronze: T,
    pub iron: T,
}

impl<T: Copy> ByStriker<T> {
    pub fn of(&self, s: Striker) -> T {
        match s {
            Striker::Mallet => self.mallet,
            Striker::Stone => self.stone,
            Striker::Bronze => self.bronze,
            Striker::Iron => self.iron,
        }
    }

    pub fn all(&self) -> [(Striker, T); 4] {
        Striker::ALL.map(|s| (s, self.of(s)))
    }
}

/// The strokes a piece of `base` strokes takes with a tool of multiplier
/// `mult` (design 3): `max(1, round_half_up(base * mult))`; a piece of none
/// (furniture, set by hand) stays at none.
pub fn strokes_for(base: u32, mult: f32) -> u32 {
    if base == 0 {
        return 0;
    }
    ((base as f64 * f64::from(mult) + 0.5 + 1e-9).floor() as u32).max(1)
}

/// When the `k`th stroke of a press counts, seconds after F: the first at
/// `first_s`, then one every `beat_s` (design 3).
pub fn stroke_at(k: u32, first_s: f32, beat_s: f32) -> f64 {
    f64::from(first_s) + f64::from(k) * f64::from(beat_s)
}

/// The strike's clock: how long F has struck this press, and the strokes
/// that land as it runs. Working means F held on a piece with its tool; any
/// stop starts the next press over.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StrikeClock {
    since_s: Option<f64>,
}

impl StrikeClock {
    /// Run the clock `dt` seconds on; the strokes that landed in that time.
    pub fn step(&mut self, working: bool, dt: f32, first_s: f32, beat_s: f32) -> u32 {
        if !working {
            self.since_s = None;
            return 0;
        }
        let t0 = self.since_s.unwrap_or(0.0);
        // A fresh press starts at zero and is stepped from there.
        let t1 = t0 + f64::from(dt.max(0.0));
        self.since_s = Some(t1);
        let landed = |t: f64| -> i64 {
            if t < f64::from(first_s) {
                0
            } else {
                ((t - f64::from(first_s)) / f64::from(beat_s.max(1e-3))).floor() as i64 + 1
            }
        };
        let before = if t0 <= 0.0 { 0 } else { landed(t0) };
        (landed(t1) - before).max(0) as u32
    }

    /// Seconds since F was pressed this press, if it is striking.
    pub fn since_s(&self) -> Option<f32> {
        self.since_s.map(|t| t as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Slots;

    fn pack(goods: &[Good]) -> Slots {
        let mut s = Slots::default();
        for g in goods {
            assert_eq!(s.give(Item::Good(*g), 1), 0);
        }
        s
    }

    /// Design 2: the tiers, the mallet at 0.
    #[test]
    fn the_tiers_and_the_lines() {
        assert_eq!(hammer_tier(Good::MALLET), Some(0));
        assert_eq!(hammer_tier(Good::STONE_HAMMER), Some(1));
        assert_eq!(hammer_tier(Good::BRONZE_HAMMER), Some(2));
        assert_eq!(hammer_tier(Good::IRON_HAMMER), Some(3));
        assert_eq!(hammer_tier(Good::PLANKS), None);
        assert_eq!(Striker::Mallet.tool(), SiteTool::Mallet);
        for s in [Striker::Stone, Striker::Bronze, Striker::Iron] {
            assert_eq!(s.tool(), SiteTool::Hammer);
            assert_eq!(Striker::of(s.good()), Some(s));
        }
    }

    /// Design 4: the best one carried, a broken one passed over, and the
    /// mallet is never a hammer.
    #[test]
    fn the_best_one_carried_strikes() {
        let both = pack(&[Good::STONE_HAMMER, Good::IRON_HAMMER, Good::MALLET]);
        assert_eq!(best_hammer(&both, |_| false), Some(Striker::Iron));
        assert_eq!(
            best_hammer(&both, |g| g == Good::IRON_HAMMER),
            Some(Striker::Stone)
        );
        assert_eq!(
            best_striker(SiteTool::Mallet, &both, |_| false),
            Some(Striker::Mallet)
        );
        let mallet = pack(&[Good::MALLET]);
        assert_eq!(best_hammer(&mallet, |_| false), None);
        assert_eq!(best_striker(SiteTool::Mallet, &mallet, |_| true), None);
    }

    /// Design 3's table at the shipped multipliers.
    #[test]
    fn strokes_by_tier() {
        let m = crate::building::planner::Tunables::shipped().hammer_strokes;
        let row = |base| Striker::ALL.map(|s| strokes_for(base, m.of(s)));
        assert_eq!(row(3), [3, 3, 2, 1], "a wall");
        assert_eq!(row(2), [2, 2, 1, 1], "a floor, a roof cell");
        assert_eq!(row(4), [4, 4, 2, 2], "a stair");
        assert_eq!(row(1), [1, 1, 1, 1], "a post, a lantern, a door");
        assert_eq!(strokes_for(0, 0.4), 0, "furniture is set by hand");
        assert_eq!(strokes_for(5, 0.5), 3, "half rounds up");
    }

    /// The first stroke at `first_s`, then one a beat; a stop starts over.
    #[test]
    fn the_clock_lands_strokes_on_the_rule() {
        let (first, beat) = (0.23, 0.5);
        let mut c = StrikeClock::default();
        let dt = 1.0 / 120.0;
        let mut at = Vec::new();
        for i in 1..=250 {
            if c.step(true, dt, first, beat) > 0 {
                at.push(i as f32 * dt);
            }
        }
        assert_eq!(at.len(), 4);
        for (k, t) in at.iter().enumerate() {
            let want = stroke_at(k as u32, first, beat) as f32;
            assert!(*t >= want && *t < want + dt * 1.01, "{k}: {t} for {want}");
        }
        assert_eq!(c.step(false, dt, first, beat), 0);
        assert_eq!(c.since_s(), None);
        // A long frame lands every stroke in it.
        assert_eq!(c.step(true, 1.3, first, beat), 3);
        // Nothing lands before first_s.
        let mut c = StrikeClock::default();
        assert_eq!(c.step(true, 0.22, first, beat), 0);
        assert_eq!(c.step(true, 0.02, first, beat), 1);
    }
}
