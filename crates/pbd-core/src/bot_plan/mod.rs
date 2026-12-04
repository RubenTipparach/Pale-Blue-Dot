//! locale: dev
//! The showcase bot's up-front task planner (`bot-pathfinding` design 4.0,
//! 4.0a, 4.0b): a goal is planned in full from the game's own rules and a
//! snapshot of the world before the bot's first input, and the same inputs
//! give the same plan, line for line. Only `BTreeMap`, `BTreeSet` and sorted
//! vectors are walked, so no hash order reaches the plan.
//!
//! A developer tool: its lines are the bot's readout and log, not the game's
//! text.

pub mod dry;
pub mod stuck;

#[cfg(test)]
mod tests;

use crate::building::costs::CostTable;
use crate::building::hammer::SiteTool;
use crate::building::shipyard::Part;
use crate::building::site::is_built;
use crate::building::yard::{self, part_of};
use crate::building::{Piece, Shape};
use std::collections::{BTreeMap, BTreeSet};

/// Where a requested good is put.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    Crate,
    Pack,
}

/// What a test may be supplied with instead of gathering (design 4.0a):
/// goods by id and tools by id. `None` on a job is a gameplay demo, where
/// everything is gathered or crafted by inputs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allowance {
    pub goods: BTreeSet<String>,
    pub tools: BTreeSet<String>,
}

impl Allowance {
    pub fn new(goods: &[&str], tools: &[&str]) -> Self {
        Self {
            goods: goods.iter().map(|g| g.to_string()).collect(),
            tools: tools.iter().map(|t| t.to_string()).collect(),
        }
    }
}

/// One thing the bot does. Every act is done by the player's inputs except
/// `Request`, which only supplies goods under a declared test allowance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Goods supplied for a test, sized to the shortfall.
    Request {
        good: String,
        count: u32,
        into: Store,
    },
    /// A good the plan must gather or craft by inputs (expanded by the
    /// gather planner; a stall until it is).
    Gather { good: String, count: u32 },
    /// Walk to stand within reach of a cell's layer.
    /// `from`: the cell stood in to strike it, where that is not its own
    /// (an edge piece such as the gate, struck from the dug basin).
    Reach {
        cell: u32,
        layer: u16,
        from: Option<u32>,
    },
    /// Strike a dig piece out with the pickaxe.
    Dig { piece: u64, cell: u32, layer: u16 },
    /// One step of a scaffold stair (the dry run's climb out of a pit):
    /// stand on `cell` at `from` and pillar `blocks` of dirt under the
    /// feet, ending on top at `from + blocks`. Scaffolding inside a site.
    Scaffold { cell: u32, from: u16, blocks: u32 },
    /// Swim up from `cell`/`layer` to the air, breathe until the breath is
    /// full, and swim back (bot-pathfinding 9.7): planned where the work
    /// under water would run past the breath.
    Surface { cell: u32, layer: u16 },
    /// Strike a piece up with its tool.
    Build {
        piece: u64,
        part: Part,
        cell: u32,
        layer: u16,
        tool: &'static str,
    },
}

/// What the plan expects to see once a step is done, checked by the stuck
/// detectors (design 4.0b).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expect {
    /// The F prompt's key the plan predicts at the step, if it uses F.
    pub prompt: Option<String>,
    /// The piece standing after the step.
    pub built: Option<u64>,
    /// The tool in hand for the step.
    pub tool: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Its number, from 1.
    pub n: usize,
    pub act: Act,
    pub expect: Expect,
}

/// A whole plan: its goal and its numbered steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub goal: String,
    pub steps: Vec<Step>,
    /// Every good the job needs, and how much of it is already held.
    pub needs: BTreeMap<String, (u32, u32)>,
    /// Every tool the job needs.
    pub tools: BTreeSet<&'static str>,
}

impl Plan {
    /// The numbered list for the readout and the plan file.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!("PLAN {} ({} steps)", self.goal, self.steps.len())];
        for (good, (need, have)) in &self.needs {
            out.push(format!("  need {good} {need} (have {have})"));
        }
        for tool in &self.tools {
            out.push(format!("  tool {tool}"));
        }
        out.extend(
            self.steps
                .iter()
                .map(|s| format!("{:4}. {}", s.n, describe(&s.act))),
        );
        out
    }
}

/// One line for an act.
pub fn describe(act: &Act) -> String {
    match act {
        Act::Request { good, count, into } => {
            let into = match into {
                Store::Crate => "the crate",
                Store::Pack => "the pack",
            };
            format!("REQUEST {count} {good} into {into} (test allowance)")
        }
        Act::Gather { good, count } => format!("GATHER {count} {good}"),
        Act::Reach {
            cell,
            layer,
            from: None,
        } => format!("reach {cell}/{layer}"),
        Act::Reach {
            cell,
            layer,
            from: Some(from),
        } => format!("reach {cell}/{layer} from {from}/{layer}"),
        Act::Dig { piece, cell, layer } => format!("dig {cell}/{layer} (piece {piece:x})"),
        Act::Surface { cell, layer } => {
            format!("surface from {cell}/{layer}, breathe, and return")
        }
        Act::Scaffold { cell, from, blocks } => format!(
            "place scaffold dirt at {cell}/{from} x{blocks}, climb to {}",
            u32::from(*from) + blocks
        ),
        Act::Build {
            piece,
            part,
            cell,
            layer,
            tool,
        } => {
            format!(
                "build {} at {cell}/{layer} with {tool} (piece {piece:x})",
                part.id()
            )
        }
    }
}

/// Why a goal could not be planned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// Pieces remain and the game's rules allow none of them: the first
    /// one and the refusal's key.
    Deadlock { piece: u64, refused: &'static str },
    /// A piece the cost table cannot price.
    Locked { piece: u64, why: String },
}

/// What the planner reads: the site's pieces in the game's order, what is
/// built, the cost table, the crate's and pack's goods and the tools held.
pub struct SiteJob<'a> {
    pub goal: &'a str,
    pub pieces: &'a [Piece],
    pub built: &'a BTreeMap<u64, Piece>,
    pub costs: &'a CostTable,
    pub scale: f32,
    pub crate_goods: &'a BTreeMap<String, u32>,
    pub pack_goods: &'a BTreeMap<String, u32>,
    pub tools_held: &'a BTreeSet<String>,
    pub allowance: Option<&'a Allowance>,
}

/// The F prompt's key a site's built piece offers (`interact.rs`,
/// `Act::Build`'s verb).
pub const BUILD_PROMPT: &str = "interact.act.build";

/// The pickaxe a dig piece is struck with.
pub const PICKAXE: &str = "pickaxe";

fn tool_id(tool: SiteTool) -> &'static str {
    match tool {
        SiteTool::Mallet => "mallet",
        SiteTool::Hammer => "hammer",
    }
}

/// The order the game's rules let `pieces` be built in from `built`: each
/// time the first piece in the site's own order that `yard::may_build`
/// allows. Deterministic, and right by construction against the rule the
/// game refuses with.
pub fn build_order(
    pieces: &[Piece],
    built: &BTreeMap<u64, Piece>,
) -> Result<Vec<Piece>, PlanError> {
    let mut built = built.clone();
    let mut left: Vec<&Piece> = pieces.iter().filter(|p| !is_built(&built, p)).collect();
    let mut out = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let now = yard::stage(pieces.iter(), &built);
        let pick = left
            .iter()
            .position(|p| yard::may_build_in(now, pieces.iter(), &built, p).is_ok());
        let Some(i) = pick else {
            let first = left[0];
            let refused = yard::may_build(pieces.iter(), &built, first)
                .err()
                .map_or("unknown", |r| r.key());
            return Err(PlanError::Deadlock {
                piece: first.id(),
                refused,
            });
        };
        let p = left.remove(i);
        built.insert(p.id(), p.clone());
        out.push(p.clone());
    }
    Ok(out)
}

/// Plan a site job in full (design 4.0): the goods short and their sources,
/// then every piece in a buildable order, each reached and struck.
pub fn plan_site(job: &SiteJob) -> Result<Plan, PlanError> {
    let order = build_order(job.pieces, job.built)?;
    // The bill and the tools, in name order.
    let mut bill: BTreeMap<String, u32> = BTreeMap::new();
    let mut tools: BTreeSet<&'static str> = BTreeSet::new();
    let mut struck: Vec<(Piece, &'static str)> = Vec::with_capacity(order.len());
    for p in &order {
        let lock = |e: crate::building::costs::Locked| PlanError::Locked {
            piece: p.id(),
            why: e.0,
        };
        let dug = part_of(p).is_some_and(Part::dug);
        let tool = if dug {
            PICKAXE
        } else {
            job.costs.tool_of(p).map_err(lock)?.map_or("hand", tool_id)
        };
        if !dug {
            for (good, n) in job.costs.cost_of(p, job.scale).map_err(lock)? {
                *bill.entry(good).or_insert(0) += n;
            }
        }
        tools.insert(tool);
        struck.push((p.clone(), tool));
    }
    let mut steps: Vec<Act> = Vec::new();
    let mut needs = BTreeMap::new();
    for (good, &need) in &bill {
        let have = job.crate_goods.get(good).copied().unwrap_or(0)
            + job.pack_goods.get(good).copied().unwrap_or(0);
        needs.insert(good.clone(), (need, have));
        if have >= need {
            continue;
        }
        let count = need - have;
        let allowed = job.allowance.is_some_and(|a| a.goods.contains(good));
        steps.push(if allowed {
            Act::Request {
                good: good.clone(),
                count,
                into: Store::Crate,
            }
        } else {
            Act::Gather {
                good: good.clone(),
                count,
            }
        });
    }
    for tool in &tools {
        if *tool == "hand" || job.tools_held.contains(*tool) {
            continue;
        }
        let allowed = job.allowance.is_some_and(|a| a.tools.contains(*tool));
        steps.push(if allowed {
            Act::Request {
                good: tool.to_string(),
                count: 1,
                into: Store::Pack,
            }
        } else {
            Act::Gather {
                good: tool.to_string(),
                count: 1,
            }
        });
    }
    let mut out: Vec<Step> = steps
        .into_iter()
        .map(|act| Step {
            n: 0,
            act,
            expect: Expect::default(),
        })
        .collect();
    for (p, tool) in struck {
        let Shape::Yard {
            cell,
            across,
            layer,
            part,
        } = p.shape
        else {
            continue;
        };
        out.push(Step {
            n: 0,
            act: Act::Reach {
                cell,
                layer,
                from: (across != cell).then_some(across),
            },
            expect: Expect::default(),
        });
        let act = if part.dug() {
            Act::Dig {
                piece: p.id(),
                cell,
                layer,
            }
        } else {
            Act::Build {
                piece: p.id(),
                part,
                cell,
                layer,
                tool,
            }
        };
        out.push(Step {
            n: 0,
            act,
            expect: Expect {
                // A built piece is struck with F held, which offers
                // `interact.act.build`; a dig piece is struck with the pick.
                prompt: (!part.dug()).then(|| BUILD_PROMPT.to_string()),
                built: Some(p.id()),
                tool: Some(tool),
            },
        });
    }
    for (i, s) in out.iter_mut().enumerate() {
        s.n = i + 1;
    }
    Ok(Plan {
        goal: job.goal.to_string(),
        steps: out,
        needs,
        tools,
    })
}
