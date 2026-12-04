//! locale: dev
//! Stuck detectors (`bot-pathfinding` design 4.0b): the bot follows its plan
//! and never reacts; when what it sees is not what the step expected, a
//! detector fires with a diagnosis of the step, the expected and observed
//! state and the likely cause. The bot then stops and reports.

use super::{Act, Step, describe};
use std::collections::BTreeMap;

/// Seconds with no progress toward a step's target before it is a stall.
pub const NO_PROGRESS_S: f64 = 3.0;
/// Metres closed that count as progress.
pub const PROGRESS_M: f32 = 0.5;
/// Seconds an act may take before its expected change is overdue.
pub const ACT_S: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detector {
    NoProgress,
    OffRoute,
    UnpredictedRefusal,
    PromptMismatch,
    NoChange,
    ResourceShort,
    /// The world reached a state the plan's order did not: a piece built
    /// ahead of an earlier planned one.
    OffPlan,
}

impl Detector {
    pub fn id(self) -> &'static str {
        match self {
            Detector::NoProgress => "no-progress",
            Detector::OffRoute => "off-route",
            Detector::UnpredictedRefusal => "unpredicted-refusal",
            Detector::PromptMismatch => "prompt-mismatch",
            Detector::NoChange => "no-change",
            Detector::ResourceShort => "resource-short",
            Detector::OffPlan => "off-plan",
        }
    }
}

/// What the bot sees this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Observed {
    pub now_s: f64,
    /// Metres to the step's target.
    pub to_target_m: f32,
    /// Cells off the planned route (0 on it).
    pub off_route_cells: u32,
    /// A cell on the route found solid that the plan's snapshot had open,
    /// and what fills it.
    pub blocked: Option<(u32, String)>,
    /// The F prompt's key shown now.
    pub prompt: Option<String>,
    /// A refusal's key shown since the step began.
    pub refusal: Option<String>,
    /// Whether the step's expected piece stands.
    pub built: bool,
    /// The crate's and pack's goods together.
    pub goods: BTreeMap<String, u32>,
    /// Goods the step needs on hand.
    pub needs: BTreeMap<String, u32>,
}

/// A stall's report: written to the readout, the log and a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnosis {
    pub step: usize,
    pub act: String,
    pub detector: Detector,
    pub expected: String,
    pub observed: String,
    pub cause: String,
}

impl Diagnosis {
    /// The log line.
    pub fn line(&self) -> String {
        format!(
            "BOT_STUCK step={} act=\"{}\" detector={} expected=\"{}\" observed=\"{}\" cause=\"{}\"",
            self.step,
            self.act,
            self.detector.id(),
            self.expected,
            self.observed,
            self.cause
        )
    }
}

/// The watch on the step in hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Watch {
    pub step: usize,
    pub began_s: f64,
    best_m: f32,
    best_s: f64,
}

impl Watch {
    pub fn new(step: &Step, now_s: f64, to_target_m: f32) -> Self {
        Self {
            step: step.n,
            began_s: now_s,
            best_m: to_target_m,
            best_s: now_s,
        }
    }

    /// Run every detector on this frame; the first that fires, in a fixed
    /// order (the most specific first).
    pub fn check(&mut self, step: &Step, obs: &Observed) -> Option<Diagnosis> {
        let d = |detector, expected: String, observed: String, cause: String| Diagnosis {
            step: step.n,
            act: describe(&step.act),
            detector,
            expected,
            observed,
            cause,
        };
        if let Some(key) = &obs.refusal {
            let cause = if key.contains(".refused.") {
                format!(
                    "refusal {key}: the plan ordered step {} before a prerequisite; prerequisite missing from the plan's rules",
                    step.n
                )
            } else {
                format!("refusal {key}: no rule in the plan predicts it")
            };
            return Some(d(
                Detector::UnpredictedRefusal,
                "no refusal".into(),
                key.clone(),
                cause,
            ));
        }
        if let (Some(want), Some(seen)) = (&step.expect.prompt, &obs.prompt)
            && want != seen
        {
            return Some(d(
                Detector::PromptMismatch,
                format!("prompt {want}"),
                format!("prompt {seen}"),
                "the target is not in the state the plan predicted".into(),
            ));
        }
        for (good, &need) in &obs.needs {
            let have = obs.goods.get(good).copied().unwrap_or(0);
            if have < need {
                return Some(d(
                    Detector::ResourceShort,
                    format!("{good} {need}"),
                    format!("{good} {have}"),
                    format!(
                        "the plan's bill or supply of {good} is {} short",
                        need - have
                    ),
                ));
            }
        }
        if obs.off_route_cells > 1 {
            return Some(d(
                Detector::OffRoute,
                "on the route".into(),
                format!("{} cells off", obs.off_route_cells),
                "the walker left the planned route".into(),
            ));
        }
        let moving = matches!(step.act, Act::Reach { .. });
        if moving {
            if obs.to_target_m < self.best_m - PROGRESS_M {
                self.best_m = obs.to_target_m;
                self.best_s = obs.now_s;
            } else if obs.now_s - self.best_s > NO_PROGRESS_S {
                let cause = match &obs.blocked {
                    Some((cell, what)) => {
                        format!("route cell {cell} blocked by {what} not in the world snapshot")
                    }
                    None => "no progress and no blocked cell seen".into(),
                };
                return Some(d(
                    Detector::NoProgress,
                    format!("closing on the target ({:.1} m best)", self.best_m),
                    format!(
                        "{:.1} m for {:.0} s",
                        obs.to_target_m,
                        obs.now_s - self.best_s
                    ),
                    cause,
                ));
            }
        } else if step.expect.built.is_some() && !obs.built && obs.now_s - self.began_s > ACT_S {
            return Some(d(
                Detector::NoChange,
                format!("piece {:x} standing", step.expect.built.unwrap_or(0)),
                "not standing".into(),
                "the act did not change what the plan expected".into(),
            ));
        }
        None
    }
}

/// What the bot does after a stall (design 4.0b): stop by default; a test
/// may opt in to one replan with the diagnosis kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnStall {
    #[default]
    Stop,
    ReplanOnce,
}
