//! Where a walker can stand aboard, and whether the helm can be walked to
//! from the gangway (`vehicle-yards` design 3, the M23 page's `walk`).
//!
//! A place to stand is a clear cell (empty, a space or a fitting, not a
//! hatch) on a solid one, with a clear cell above it for the head. A walker
//! steps to a cell beside it up to one layer up or down, and climbs or
//! drops along a hatch's ladder.

use super::{Block, ShipCell, ShipConfig, ShipDesign};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Walk {
    pub start: Option<ShipCell>,
    pub goal: Option<ShipCell>,
    /// Every cell reached from the gangway, standing or on a ladder.
    pub reach: BTreeSet<ShipCell>,
    /// The helm is among them.
    pub ok: bool,
    /// Hold and cabin floors with one layer of headroom: cargo only.
    pub cramped: Vec<ShipCell>,
}

pub struct Footing<'a> {
    config: &'a ShipConfig,
    design: &'a ShipDesign,
}

impl<'a> Footing<'a> {
    pub fn new(config: &'a ShipConfig, design: &'a ShipDesign) -> Self {
        Self { config, design }
    }

    pub fn clear(&self, c: ShipCell) -> bool {
        self.design
            .at(c)
            .is_none_or(|b| self.config.kind(b).clear())
    }

    fn solid(&self, c: ShipCell) -> bool {
        self.design
            .at(c)
            .is_some_and(|b| self.config.kind(b).solid())
    }

    pub fn ladder(&self, c: ShipCell) -> bool {
        self.design.at(c) == Some(Block::Hatch)
    }

    pub fn floor(&self, c: ShipCell) -> bool {
        self.clear(c) && !self.ladder(c) && self.solid(c.up(-1))
    }

    pub fn headroom(&self, c: ShipCell) -> bool {
        self.clear(c.up(1))
    }

    /// A walker can stand here.
    pub fn stand(&self, c: ShipCell) -> bool {
        self.floor(c) && self.headroom(c)
    }
}

pub fn walk(config: &ShipConfig, design: &ShipDesign) -> Walk {
    let f = Footing::new(config, design);
    let mut out = Walk::default();
    for (&c, &b) in &design.cells {
        if matches!(b, Block::Hold | Block::Cabin) && f.floor(c) && !f.headroom(c) {
            out.cramped.push(c);
        }
        if b == Block::Gangway && out.start.is_none() {
            out.start = Some(c);
        }
        if b == Block::Helm && out.goal.is_none() {
            out.goal = Some(c);
        }
    }
    let Some((lo, hi)) = design.layers() else {
        return out;
    };
    let Some(start) = out.start.filter(|&s| f.stand(s)) else {
        return out;
    };
    let mut stack = vec![start];
    out.reach.insert(start);
    let go = |c: ShipCell, stack: &mut Vec<ShipCell>, reach: &mut BTreeSet<ShipCell>| {
        if reach.insert(c) {
            stack.push(c);
        }
    };
    while let Some(c) = stack.pop() {
        if f.ladder(c) {
            // Off the ladder at its head or foot.
            for n in c.around() {
                for step in [0, 1] {
                    if f.stand(n.up(step)) {
                        go(n.up(step), &mut stack, &mut out.reach);
                    }
                }
            }
            // Down the ladder to the next rung or floor.
            let mut below = c.up(-1);
            while below.layer >= lo {
                if f.ladder(below) || f.stand(below) {
                    go(below, &mut stack, &mut out.reach);
                    break;
                }
                if !f.clear(below) {
                    break;
                }
                below = below.up(-1);
            }
            if f.ladder(c.up(1)) {
                go(c.up(1), &mut stack, &mut out.reach);
            }
            continue;
        }
        for n in c.around() {
            for step in [-1, 0, 1] {
                if f.stand(n.up(step)) {
                    go(n.up(step), &mut stack, &mut out.reach);
                }
            }
            for step in [-1, 0] {
                if f.ladder(n.up(step)) {
                    go(n.up(step), &mut stack, &mut out.reach);
                }
            }
        }
        // Up a ladder from its foot.
        let mut above = c.up(1);
        while above.layer <= hi {
            if f.ladder(above) {
                go(above, &mut stack, &mut out.reach);
                break;
            }
            if !f.clear(above) {
                break;
            }
            above = above.up(1);
        }
    }
    out.ok = out.goal.is_some_and(|g| out.reach.contains(&g));
    out
}
