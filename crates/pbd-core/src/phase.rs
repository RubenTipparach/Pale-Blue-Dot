//! Which roadmap phase the build plays, and what waits for a later one
//! (`early-power` design 16.4): `assets/config/phases.ron`.
//!
//! A gate, never a deletion. A recipe, a mission or a town want listed for
//! a later phase is built and kept; it is only not offered to new play. A
//! world that already holds it keeps it (CLAUDE.md, "Saved games survive
//! every change"), and setting `now` to its phase offers it again with no
//! code changed.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// The shipped `assets/config/phases.ron`.
pub const PHASES_RON: &str = include_str!("../../../assets/config/phases.ron");

/// What waits for one later phase.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Later {
    /// The phase that brings it.
    pub phase: u8,
    /// Recipe codes not offered until then.
    #[serde(default)]
    pub recipes: Vec<String>,
    /// Mission ids left out of their tree until then.
    #[serde(default)]
    pub missions: Vec<String>,
    /// Town wants not posted until then.
    #[serde(default)]
    pub wants: Vec<String>,
}

/// `assets/config/phases.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Phases {
    /// The roadmap phase this build plays.
    pub now: u8,
    #[serde(default)]
    pub later: Vec<Later>,
}

impl Default for Phases {
    fn default() -> Self {
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        Self {
            now: 4,
            later: vec![Later {
                phase: 5,
                recipes: list(&[
                    "copper-wire",
                    "dynamo",
                    "water-mill",
                    "power-pole",
                    "electric-lamp",
                    "motor",
                    "bellows",
                    "electric-stove",
                    "boiler",
                    "daylight-switch",
                    "lever",
                    "electric-fence",
                    "control-board",
                ]),
                missions: list(&[
                    "dynamo",
                    "water-mill",
                    "turn",
                    "poles",
                    "line",
                    "line-lamps",
                    "sluice",
                    "motor-grinder",
                    "bellows",
                    "motor-mixer",
                    "daylight",
                ]),
                wants: list(&["power"]),
            }],
        }
    }
}

impl Phases {
    /// The shipped file, parsed and checked.
    pub fn shipped() -> &'static Phases {
        static SHIPPED: OnceLock<Phases> = OnceLock::new();
        SHIPPED.get_or_init(|| {
            let p: Phases = ron::from_str(PHASES_RON).expect("phases.ron parses");
            p.validate().expect("phases.ron is valid");
            p
        })
    }

    /// Every phase played: nothing waits.
    pub fn all_open() -> Phases {
        Phases {
            now: u8::MAX,
            later: Vec::new(),
        }
    }

    /// The same list played at `now`.
    pub fn at(&self, now: u8) -> Phases {
        Phases {
            now,
            later: self.later.clone(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.now == 0 {
            return Err("now must be at least 1".into());
        }
        let mut phases = BTreeSet::new();
        for l in &self.later {
            if l.phase == 0 {
                return Err("a later phase must be above 0".into());
            }
            if !phases.insert(l.phase) {
                return Err(format!("phase {} listed twice", l.phase));
            }
        }
        for (what, pick) in [
            (
                "recipe",
                (|l: &Later| &l.recipes) as fn(&Later) -> &Vec<String>,
            ),
            ("mission", |l: &Later| &l.missions),
            ("want", |l: &Later| &l.wants),
        ] {
            let mut seen = BTreeSet::new();
            for name in self.later.iter().flat_map(pick) {
                if !crate::records::is_word(name) {
                    return Err(format!("{what} {name:?} is not a word"));
                }
                if !seen.insert(name.as_str()) {
                    return Err(format!("{what} {name} listed twice"));
                }
            }
        }
        Ok(())
    }

    /// The lists still waiting at `now`.
    fn waiting(&self) -> impl Iterator<Item = &Later> {
        self.later.iter().filter(|l| l.phase > self.now)
    }

    /// Whether recipe `code` waits for a later phase.
    pub fn recipe_later(&self, code: &str) -> bool {
        self.waiting().any(|l| l.recipes.iter().any(|r| r == code))
    }

    /// Whether mission `id` waits for a later phase.
    pub fn mission_later(&self, id: &str) -> bool {
        self.waiting().any(|l| l.missions.iter().any(|m| m == id))
    }

    /// Whether the town want `name` waits for a later phase.
    pub fn want_later(&self, name: &str) -> bool {
        self.waiting().any(|l| l.wants.iter().any(|w| w == name))
    }

    /// Every recipe code that waits.
    pub fn recipes_later(&self) -> BTreeSet<String> {
        self.waiting()
            .flat_map(|l| l.recipes.iter().cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_is_the_codes_default() {
        assert_eq!(*Phases::shipped(), Phases::default());
    }

    #[test]
    fn a_bad_row_is_refused() {
        let p = Phases {
            now: 0,
            ..Phases::default()
        };
        assert!(p.validate().is_err());
        let mut p = Phases::default();
        p.later.push(p.later[0].clone());
        assert!(p.validate().is_err(), "a phase twice");
        let mut p = Phases::default();
        p.later[0].recipes.push("dynamo".into());
        assert!(p.validate().is_err(), "a recipe twice");
        let mut p = Phases::default();
        p.later[0].missions.push("Not A Word".into());
        assert!(p.validate().is_err());
        let mut p = Phases::default();
        p.later[0].phase = 0;
        assert!(p.validate().is_err());
    }

    /// Phase 4 holds electricity back; phase 5 offers it again, with
    /// nothing else changed.
    #[test]
    fn phase_five_opens_what_phase_four_holds_back() {
        let four = Phases::default();
        assert!(four.recipe_later("dynamo"));
        assert!(four.mission_later("poles"));
        assert!(four.want_later("power"));
        assert!(!four.recipe_later("windmill"));
        assert!(!four.mission_later("windmill"));
        let five = four.at(5);
        assert!(!five.recipe_later("dynamo"));
        assert!(!five.mission_later("poles"));
        assert!(!five.want_later("power"));
        assert!(five.recipes_later().is_empty());
        assert!(Phases::all_open().recipes_later().is_empty());
    }
}
