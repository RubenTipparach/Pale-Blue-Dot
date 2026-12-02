//! The steward (`world-persistence` decision 7, the part `town-growth` task
//! 2 needs): a world clock in world days, processes that step once a
//! period, and `evaluated_through` per process in the record store.
//!
//! - **The clock** is the world's own: a world day is
//!   [`crate::daylight::DAY_S`] seconds of the world time the save keeps,
//!   which passes only while the world is played. Nothing here reads a
//!   wall clock, so a world closed for a month opens on the day it closed.
//! - **A process** has an id (a [`super::is_word`]) and a period in world
//!   days. Its last stepped period is kept in the `steward` record, one map
//!   for every process, written by the world as the process.
//! - **Due periods** run in order, oldest first, at load and each world
//!   day: a world opened after many days of play steps every missed one,
//!   and a test holds the stepwise answer to a closed form.

use super::Record;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const STEWARD_KIND: &str = "steward";
pub const STEWARD_SCHEMA: u32 = 1;
pub const STEWARD_ID: u64 = 0;

/// One world process the steward runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Process {
    pub id: &'static str,
    /// World days between its steps; never 0.
    pub period_days: u64,
}

/// What the steward keeps: the last period each process stepped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steward {
    pub evaluated_through: BTreeMap<String, u64>,
}

impl Steward {
    pub fn of(records: &super::Records) -> Self {
        records
            .get(STEWARD_KIND, STEWARD_ID)
            .and_then(|r| r.read())
            .unwrap_or_default()
    }

    pub fn record(&self) -> Record {
        Record::of(STEWARD_KIND, STEWARD_ID, STEWARD_SCHEMA, self)
    }

    /// The periods of `process` due on world day `today`, oldest first. A
    /// process never stepped is due only its current period: what came
    /// before it existed is not caught up.
    pub fn due(&self, process: Process, today: u64) -> std::ops::RangeInclusive<u64> {
        let now = today / process.period_days.max(1);
        match self.evaluated_through.get(process.id) {
            Some(&last) => last + 1..=now,
            None => now..=now,
        }
    }

    /// Mark `period` stepped for `process`.
    pub fn stepped(&mut self, process: Process, period: u64) {
        self.evaluated_through
            .insert(process.id.to_string(), period);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROW: Process = Process {
        id: "test-grow",
        period_days: 1,
    };

    /// A test process: a store that gains 3 a day and pays 1 a day has a
    /// closed form.
    fn step(v: u64) -> u64 {
        (v + 3).saturating_sub(1)
    }

    /// Task 2.3: stepwise through the steward equals the closed form, and a
    /// period is never stepped twice.
    #[test]
    fn closed_form_equals_stepwise() {
        let mut s = Steward::default();
        let mut v = 5;
        // First met on day 10: only day 10 is due.
        for p in s.due(GROW, 10) {
            v = step(v);
            s.stepped(GROW, p);
        }
        // Played on to day 40 in one load: days 11..=40 run, in order.
        let mut ran = Vec::new();
        for p in s.due(GROW, 40) {
            v = step(v);
            ran.push(p);
            s.stepped(GROW, p);
        }
        assert_eq!(ran, (11..=40).collect::<Vec<_>>());
        assert_eq!(v, 5 + 2 * 31);
        assert!(s.due(GROW, 40).is_empty());
    }

    /// Task 2.3: the clock does not move while the world is closed: the
    /// day is the saved world time's, so reopening on it runs nothing, and
    /// the record round-trips.
    #[test]
    fn the_clock_does_not_move_while_closed() {
        let mut s = Steward::default();
        let saved_s = 12.5 * f64::from(crate::daylight::DAY_S);
        let day = crate::daylight::Clock { seconds: saved_s }.day();
        for p in s.due(GROW, day) {
            s.stepped(GROW, p);
        }
        let back: Steward = s.record().read().unwrap();
        assert_eq!(back, s);
        let reopened = crate::daylight::Clock { seconds: saved_s }.day();
        assert!(back.due(GROW, reopened).is_empty());
    }
}
