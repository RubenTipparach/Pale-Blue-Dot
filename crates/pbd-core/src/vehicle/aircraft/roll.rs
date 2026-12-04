//! Rolling an aircraft out (`vehicle-yards` design 15, task 8.5): each part
//! is a good made at the hangar bench, a design's bill is one part a cell,
//! and Roll out at a finished hangar's bench takes the bill from the pack
//! and writes the aircraft's record. The rule here is the order of the
//! refusals, the sums and the words; the app takes the goods and writes the
//! record.

use super::plane::{Check, check};
use super::{AircraftConfig, PlaneDesign, PlanePart};
use crate::goods::Good;
use crate::locale::{Localized, tr, tr_with};
use std::collections::BTreeMap;

impl PlanePart {
    /// The part's own word in its good's code: `prop-engine`.
    pub fn code(self) -> &'static str {
        match self {
            PlanePart::Cockpit => "cockpit",
            PlanePart::Fuselage => "fuselage",
            PlanePart::PropEngine => "prop-engine",
            PlanePart::Jet => "jet",
            PlanePart::Wing => "wing",
            PlanePart::Tailplane => "tailplane",
            PlanePart::Fin => "fin",
            PlanePart::RotorMast => "rotor-mast",
            PlanePart::TailRotor => "tail-rotor",
            PlanePart::TiltNacelle => "tilt-nacelle",
            PlanePart::LandingGear => "landing-gear",
            PlanePart::Float => "float",
            PlanePart::FuelTank => "fuel-tank",
            PlanePart::CargoPod => "cargo-pod",
            PlanePart::UtilityPod => "utility-pod",
        }
    }

    /// The good it is in the pack: `part-<code>`.
    pub fn good(self) -> Good {
        Good::by_code(&format!("part-{}", self.code())).expect("every plane part has its good")
    }
}

impl super::AirshipPart {
    pub fn code(self) -> &'static str {
        use super::AirshipPart::*;
        match self {
            GasCell => "gas-cell",
            Gondola => "gondola",
            EnginePod => "engine-pod",
            AirshipFin => "airship-fin",
            BallastTank => "ballast-tank",
            MooringCone => "mooring-cone",
        }
    }

    pub fn good(self) -> Good {
        Good::by_code(&format!("part-{}", self.code())).expect("every airship part has its good")
    }
}

/// Goods by code and count.
pub type Inputs = &'static [(&'static str, u16)];

/// A part's good's code, its seconds at the bench and its inputs.
pub type PartRecipe = (&'static str, f32, Inputs);

/// The station every part is made at.
pub const BENCH: &str = "hangar-bench";

/// What each part costs: the M24 page's `cost`, its circuit the control
/// board, its polymer rubber and its alloy plate the steel plate (design
/// 15). `recipes.ron` holds these, held to this table by its test.
pub const PART_RECIPES: [PartRecipe; 21] = [
    (
        "part-cockpit",
        8.0,
        &[
            ("glass", 3),
            ("control-board", 2),
            ("steel-ingot", 1),
            ("cloth", 1),
        ],
    ),
    ("part-fuselage", 3.0, &[("steel-ingot", 1), ("rubber", 1)]),
    (
        "part-prop-engine",
        10.0,
        &[
            ("steel-ingot", 3),
            ("copper-ingot", 2),
            ("control-board", 1),
        ],
    ),
    (
        "part-jet",
        12.0,
        &[("steel-ingot", 3), ("steel-plate", 2), ("control-board", 2)],
    ),
    ("part-wing", 3.0, &[("steel-ingot", 1), ("cloth", 1)]),
    ("part-tailplane", 2.0, &[("steel-ingot", 1)]),
    ("part-fin", 2.0, &[("steel-ingot", 1)]),
    (
        "part-rotor-mast",
        12.0,
        &[
            ("steel-ingot", 4),
            ("steel-plate", 2),
            ("control-board", 2),
            ("bronze-ingot", 2),
        ],
    ),
    (
        "part-tail-rotor",
        4.0,
        &[("steel-ingot", 1), ("bronze-ingot", 1)],
    ),
    (
        "part-tilt-nacelle",
        10.0,
        &[
            ("steel-ingot", 2),
            ("copper-ingot", 2),
            ("control-board", 2),
        ],
    ),
    (
        "part-landing-gear",
        3.0,
        &[("steel-ingot", 1), ("rubber", 1)],
    ),
    ("part-float", 3.0, &[("steel-ingot", 1), ("planks", 2)]),
    ("part-fuel-tank", 3.0, &[("steel-ingot", 1), ("rubber", 1)]),
    ("part-cargo-pod", 3.0, &[("steel-ingot", 1), ("planks", 2)]),
    (
        "part-utility-pod",
        4.0,
        &[("steel-ingot", 1), ("glass", 1), ("control-board", 1)],
    ),
    ("part-gas-cell", 3.0, &[("cloth", 3), ("rubber", 1)]),
    (
        "part-gondola",
        8.0,
        &[("steel-ingot", 2), ("glass", 2), ("planks", 3)],
    ),
    (
        "part-engine-pod",
        8.0,
        &[
            ("steel-ingot", 2),
            ("copper-ingot", 2),
            ("control-board", 1),
        ],
    ),
    ("part-airship-fin", 2.0, &[("cloth", 1), ("steel-ingot", 1)]),
    (
        "part-ballast-tank",
        3.0,
        &[("steel-ingot", 1), ("rubber", 1)],
    ),
    ("part-mooring-cone", 3.0, &[("steel-ingot", 2)]),
];

/// The two materials the parts need that `advanced-smelting` design 3
/// names, brought forward with them (design 15): code, station, seconds,
/// inputs and output.
pub const MATERIAL_RECIPES: [(&str, &str, f32, Inputs); 2] = [
    ("rubber", "tar-kiln", 6.0, &[("tar", 1), ("leather", 1)]),
    (
        "control-board",
        "workbench",
        4.0,
        &[("copper-wire", 2), ("steel-plate", 1)],
    ),
];

/// A design's bill: how many of each part it takes, one a cell.
pub fn bill(design: &PlaneDesign) -> BTreeMap<PlanePart, u32> {
    design.counts()
}

/// The hangar it would roll out of, as its rules see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bay {
    /// Every piece of the hangar is built (`yard::working`).
    pub working: bool,
    /// A craft already stands on its apron.
    pub occupied: bool,
}

/// Why a design does not roll out.
#[derive(Clone, Debug, PartialEq)]
pub enum Refused {
    Unfinished,
    Occupied,
    Empty,
    /// The design's first failing check.
    Fails(Check),
    /// The pack is short of a part: how many the design needs, and has.
    Short {
        part: PlanePart,
        need: u32,
        have: u32,
    },
}

impl Refused {
    pub fn text(&self) -> Localized {
        match self {
            Refused::Unfinished => tr("hangar.unfinished"),
            Refused::Occupied => tr("aircraft.roll.occupied"),
            Refused::Empty => tr("aircraft.check.empty"),
            Refused::Fails(c) => check_text(c),
            Refused::Short { part, need, have } => tr_with(
                "aircraft.roll.short",
                &[("count", &(need - have)), ("part", &part.good().name())],
            ),
        }
    }
}

/// Whether a design rolls out of this bay from a pack holding `have` of
/// each part, in the order a player meets them: the hangar, the apron, the
/// design, the pack. `Ok` is the bill to take.
pub fn check_roll(
    config: &AircraftConfig,
    design: &PlaneDesign,
    bay: Bay,
    have: &dyn Fn(PlanePart) -> u32,
) -> Result<BTreeMap<PlanePart, u32>, Refused> {
    if !bay.working {
        return Err(Refused::Unfinished);
    }
    if bay.occupied {
        return Err(Refused::Occupied);
    }
    if design.is_empty() {
        return Err(Refused::Empty);
    }
    let checks = check(config, design);
    if let Some(first) = checks.failing().next() {
        return Err(Refused::Fails(first.clone()));
    }
    let bill = bill(design);
    for (&part, &need) in &bill {
        let have = have(part);
        if have < need {
            return Err(Refused::Short { part, need, have });
        }
    }
    Ok(bill)
}

/// Text with its named values, each written as a string.
fn said(key: &str, args: &[(&str, String)]) -> Localized {
    let args: Vec<(&str, &dyn std::fmt::Display)> = args
        .iter()
        .map(|(k, v)| (*k, v as &dyn std::fmt::Display))
        .collect();
    tr_with(key, &args)
}

/// A check in the builder's words (`aircraft.check.*`), its numbers
/// rounded as the M24 page shows them.
pub fn check_text(check: &Check) -> Localized {
    let one = |key: &str| tr(&format!("aircraft.check.{key}"));
    let with = |key: &str, args: &[(&str, String)]| said(&format!("aircraft.check.{key}"), args);
    let n = |v: u32| v.to_string();
    let r0 = |v: f64| format!("{v:.0}");
    let r1 = |v: f64| format!("{v:.1}");
    let r2 = |v: f64| format!("{v:.2}");
    match check {
        Check::Empty => one("empty"),
        Check::Seats { count } => with("seats", &[("count", n(*count))]),
        Check::NoCockpit => one("no-cockpit"),
        Check::CockpitBlocked { by } => {
            with("cockpit-blocked", &[("part", by.good().name().to_string())])
        }
        Check::Joined => one("joined"),
        Check::Loose { count } => with("loose", &[("count", n(*count))]),
        Check::Engines { kw } => with("engines", &[("kw", r0(*kw))]),
        Check::NoEngine => one("no-engine"),
        Check::PropDiscBlocked => one("prop-disc-blocked"),
        Check::JetExhaustBlocked => one("jet-exhaust-blocked"),
        Check::Fuel { kg } => with("fuel", &[("kg", r0(*kg))]),
        Check::NoFuel => one("no-fuel"),
        Check::Wheels { count, skids } => with(
            if *skids { "skids" } else { "wheels" },
            &[("count", n(*count))],
        ),
        Check::Floats { count } => with("floats", &[("count", n(*count))]),
        Check::NothingToStandOn => one("nothing-to-stand-on"),
        Check::Hovers { margin } => with("hovers", &[("margin", r2(*margin))]),
        Check::Runway { stall_m_s } => with("runway", &[("speed", r0(*stall_m_s))]),
        Check::VerticalOnly {
            stall_m_s,
            limit_m_s,
        } => with(
            "vertical-only",
            &[("speed", r0(*stall_m_s)), ("limit", r0(*limit_m_s))],
        ),
        Check::CannotTakeOff {
            stall_m_s,
            limit_m_s,
        } => with(
            "cannot-take-off",
            &[("speed", r0(*stall_m_s)), ("limit", r0(*limit_m_s))],
        ),
        Check::RotorsTooWeak { margin } => with("rotors-too-weak", &[("margin", r2(*margin))]),
        Check::CannotFly => one("cannot-fly"),
        Check::TailRotor => one("tail-rotor"),
        Check::TailRotorTooClose => one("tail-rotor-too-close"),
        Check::NoTailRotor => one("no-tail-rotor"),
        Check::Contrarotating { masts } => with("contrarotating", &[("count", n(*masts))]),
        Check::NacellePairs { count } => with("nacelle-pairs", &[("count", n(*count))]),
        Check::NacelleUnpaired => one("nacelle-unpaired"),
        Check::Balanced { ahead_m } => with("balanced", &[("metres", r2(*ahead_m))]),
        Check::TailHeavy { behind_m } => with("tail-heavy", &[("metres", r2(*behind_m))]),
        Check::NoseHeavy { ahead_m } => with("nose-heavy", &[("metres", r2(*ahead_m))]),
        Check::HangsLevel { off_m } => with("hangs-level", &[("metres", r2(*off_m))]),
        Check::TipsOver { off_m, ahead } => with(
            if *ahead {
                "tips-over-ahead"
            } else {
                "tips-over-behind"
            },
            &[("metres", r2(*off_m))],
        ),
        Check::Ailerons { count } => with("ailerons", &[("count", n(*count))]),
        Check::NoAileron => one("no-aileron"),
        Check::Elevators { count } => with("elevators", &[("count", n(*count))]),
        Check::NoElevator => one("no-elevator"),
        Check::Rudders { count } => with("rudders", &[("count", n(*count))]),
        Check::NoRudder => one("no-rudder"),
        Check::FitsDoor { width_m, door_m } => with(
            "fits-door",
            &[("width", r1(*width_m)), ("door", r0(*door_m))],
        ),
        Check::TooWide { width_m, door_m } => with(
            "too-wide",
            &[("width", r1(*width_m)), ("door", r0(*door_m))],
        ),
    }
}
