//! `vehicle-yards` design 11 (task 10.2): the dock's states from its
//! works and water, the panel's actions and refusals, and the gate as a
//! wall to the water rule, on a small grid of its own: a row of columns,
//! the sea at one end, the basin beyond the gate, the land at the other.

use super::*;
use crate::liquid::{Queue, Rules};
use std::collections::BTreeMap;

/// Layers a column's ids are spaced by.
const L: u32 = 16;
/// The sea's first air layer.
const SEA: u16 = 6;
/// The basin's floor.
const FLOOR: u16 = 2;
/// The sea's columns are 0 to 3, the basin's 4 to 8, the land's 9.
const MOUTH: u32 = 3;
const BASIN: std::ops::RangeInclusive<u32> = 4..=8;

struct Row {
    cells: BTreeMap<u32, Cell>,
    /// Whether the basin is joined to the sea (the gate passes).
    joined: bool,
}

fn id(col: u32, layer: u16) -> u32 {
    col * L + u32::from(layer)
}

fn col(id: u32) -> u32 {
    id / L
}

impl Row {
    fn new() -> Self {
        let mut cells = BTreeMap::new();
        for c in 0..=9u32 {
            for l in 0..L as u16 {
                let cell = match c {
                    0..=3 if l == 0 => Cell::Neutral,
                    0..=3 if l < SEA => Cell::Source,
                    4..=8 if l < FLOOR => Cell::Neutral,
                    9 if l <= SEA + 1 => Cell::Neutral,
                    _ => Cell::Air,
                };
                cells.insert(id(c, l), cell);
            }
        }
        Row {
            cells,
            joined: false,
        }
    }

    fn water(&self) -> Water {
        Water::of(
            self.basin()
                .into_iter()
                .map(|(c, l)| self.cells[&id(c, l)].material().unwrap_or(Material::Stone)),
        )
    }

    fn basin(&self) -> Vec<(u32, u16)> {
        BASIN
            .flat_map(|c| (FLOOR..SEA).map(move |l| (c, l)))
            .collect()
    }

    fn wet(&self) -> Vec<(u32, u16)> {
        self.basin()
            .into_iter()
            .filter(|&(c, l)| self.cells[&id(c, l)].is_liquid())
            .collect()
    }
}

impl Grid for Row {
    fn cell(&self, at: u32) -> Cell {
        self.cells.get(&at).copied().unwrap_or(Cell::Neutral)
    }
    fn set(&mut self, at: u32, cell: Cell) {
        self.cells.insert(at, cell);
    }
    fn around(&self, at: u32) -> [Option<u32>; 8] {
        let (c, l) = (col(at), (at % L) as u16);
        let mut out = [None; 8];
        if u32::from(l) + 1 < L {
            out[crate::liquid::UP] = Some(id(c, l + 1));
        }
        if c > 0 {
            out[crate::liquid::SIDE] = Some(id(c - 1, l));
        }
        if c < 9 {
            out[crate::liquid::SIDE + 1] = Some(id(c + 1, l));
        }
        if l > 0 {
            out[crate::liquid::DOWN] = Some(id(c, l - 1));
        }
        out
    }
    fn sea(&self, at: u32) -> bool {
        let (c, l) = (col(at), (at % L) as u16);
        l < SEA && (c <= MOUTH || self.joined)
    }
}

/// Every cell of the row queued, and the rule run until it is still.
fn settle(row: &mut Row, works: Works) {
    row.joined = works.passes();
    let closed: BTreeSet<(u32, u32)> = if works.passes() {
        BTreeSet::new()
    } else {
        [edge(MOUTH, *BASIN.start())].into_iter().collect()
    };
    let mut gated = Gated {
        grid: row,
        closed: &closed,
        key: col,
    };
    let mut queue = Queue::new();
    let ids: Vec<u32> = gated.grid.cells.keys().copied().collect();
    for at in ids {
        queue.touch(&gated, at);
    }
    queue.settle(&mut gated, Rules::default(), 400);
    assert!(queue.is_empty(), "the rule settles");
}

const FULL: Water = Water { wet: 20, cells: 20 };
const DRY: Water = Water { wet: 0, cells: 20 };
const PART: Water = Water { wet: 7, cells: 20 };

#[test]
fn the_five_states_come_from_the_works_and_the_water() {
    assert_eq!(state(Works::Shut, DRY), State::Dry);
    assert_eq!(state(Works::Flood, PART), State::Flooding);
    assert_eq!(
        state(Works::Flood, DRY),
        State::Flooding,
        "the sluices open"
    );
    assert_eq!(state(Works::Flood, FULL), State::Flooded);
    assert_eq!(state(Works::Shut, FULL), State::Flooded, "shut again, full");
    assert_eq!(state(Works::Drain, PART), State::Draining);
    assert_eq!(state(Works::Drain, DRY), State::Dry);
    assert_eq!(state(Works::Open, FULL), State::GateOpen);
    assert_eq!(state(Works::Shut, PART), State::Flooding);
    for s in [
        State::Dry,
        State::Flooding,
        State::Flooded,
        State::Draining,
        State::GateOpen,
    ] {
        assert!(!s.text().to_string().is_empty(), "{s:?}");
    }
    assert_eq!(State::GateOpen.text().to_string(), "Gate open");
}

#[test]
fn each_action_is_refused_with_its_reason() {
    use Action::*;
    for a in Action::ALL {
        assert_eq!(act(false, Works::Shut, DRY, a), Err(Refused::Unfinished));
    }
    assert_eq!(act(true, Works::Shut, DRY, Flood), Ok(Works::Flood));
    assert_eq!(act(true, Works::Shut, FULL, Flood), Err(Refused::Flooded));
    assert_eq!(act(true, Works::Open, FULL, Flood), Err(Refused::GateOpen));
    assert_eq!(
        act(true, Works::Shut, PART, OpenGate),
        Err(Refused::FloodFirst)
    );
    assert_eq!(
        act(true, Works::Flood, PART, OpenGate),
        Err(Refused::FloodFirst)
    );
    assert_eq!(act(true, Works::Flood, FULL, OpenGate), Ok(Works::Open));
    assert_eq!(
        act(true, Works::Open, FULL, OpenGate),
        Err(Refused::GateOpen)
    );
    assert_eq!(act(true, Works::Open, FULL, Drain), Err(Refused::ShutFirst));
    assert_eq!(act(true, Works::Shut, DRY, Drain), Err(Refused::Dry));
    assert_eq!(act(true, Works::Flood, FULL, Drain), Ok(Works::Drain));
    assert_eq!(act(true, Works::Shut, FULL, ShutGate), Err(Refused::Shut));
    assert_eq!(act(true, Works::Open, FULL, ShutGate), Ok(Works::Shut));
    assert_eq!(
        Refused::FloodFirst.text().to_string(),
        "Flood the dock first"
    );
    for a in Action::ALL {
        assert!(!a.text().to_string().is_empty(), "{a:?}");
    }
    assert_eq!(Action::OpenGate.text().to_string(), "Open gate");
    for r in [
        Refused::Unfinished,
        Refused::GateOpen,
        Refused::Flooded,
        Refused::ShutFirst,
        Refused::Dry,
        Refused::FloodFirst,
        Refused::Shut,
    ] {
        assert!(!r.text().to_string().is_empty(), "{r:?}");
    }
}

/// A shut gate holds the sea, whatever the rule looks at; the same basin
/// with no gate floods, so it is the gate that holds it.
#[test]
fn a_shut_gate_holds_the_sea() {
    let mut row = Row::new();
    settle(&mut row, Works::Shut);
    assert!(row.water().dry(), "{:?}", row.water());
    settle(&mut row, Works::Drain);
    assert!(row.water().dry());
    assert_eq!(state(Works::Shut, row.water()), State::Dry);
    // No gate at all: the sea comes in.
    let mut open = Row::new();
    settle(&mut open, Works::Open);
    assert!(open.water().full());
}

/// Flood lets the sea in by the rule's own flow until the basin is level
/// with the sea, no higher; then the gate may open, and shut again with the
/// basin still flooded.
#[test]
fn flood_fills_the_basin_to_the_seas_level() {
    let mut row = Row::new();
    settle(&mut row, Works::Shut);
    let works = act(true, Works::Shut, row.water(), Action::OpenGate);
    assert_eq!(works, Err(Refused::FloodFirst), "not before it is flooded");
    let works = act(true, Works::Shut, row.water(), Action::Flood).unwrap();
    settle(&mut row, works);
    assert_eq!(row.water(), FULL);
    assert_eq!(state(works, row.water()), State::Flooded);
    for c in BASIN {
        assert_eq!(row.cells[&id(c, SEA)], Cell::Air, "level with the sea");
        assert_eq!(row.cells[&id(c, FLOOR)], Cell::Source);
    }
    let works = act(true, works, row.water(), Action::OpenGate).unwrap();
    settle(&mut row, works);
    assert_eq!(state(works, row.water()), State::GateOpen);
    let works = act(true, works, row.water(), Action::ShutGate).unwrap();
    settle(&mut row, works);
    assert_eq!(state(works, row.water()), State::Flooded, "stays flooded");
}

/// Drain takes four cells a second, the highest first, until the basin is
/// dry; the rule, not queued by the pump, never renews what it took.
#[test]
fn drain_empties_the_basin_at_its_rate_highest_first() {
    let mut row = Row::new();
    settle(&mut row, Works::Flood);
    assert!(row.water().full());
    let works = act(true, Works::Flood, row.water(), Action::Drain).unwrap();
    let mut carry = 0.0;
    let mut seconds = 0;
    let mut first = Vec::new();
    while !row.water().dry() {
        // A second in tenths, as frames take it.
        let mut n = 0;
        for _ in 0..10 {
            n += pumped(4.0, 0.1, &mut carry);
        }
        assert_eq!(n, 4, "four a second");
        let took = pump(row.wet(), n);
        if first.is_empty() {
            first = took.clone();
        }
        for (c, l) in took {
            row.cells.insert(id(c, l), Cell::Air);
        }
        seconds += 1;
        assert!(seconds <= 5);
        let wet = row.water();
        if !wet.dry() {
            assert_eq!(state(works, wet), State::Draining);
        }
    }
    assert_eq!(seconds, 5, "20 cells at 4 a second");
    assert!(first.iter().all(|&(_, l)| l == SEA - 1), "the top first");
    assert_eq!(state(works, row.water()), State::Dry);
    // The pump's cells are not queued; a settle with the gate shut finds
    // nothing to fill.
    settle(&mut row, works);
    assert!(row.water().dry());
}

/// The shipped shipyard's gate edges are each a seaward basin cell and the
/// mouth beside it, and the dock's record reads back, none as shut.
#[test]
fn the_gate_closes_the_mouth_and_the_record_round_trips() {
    use crate::building::plan::flat_patch;
    use crate::building::presets::Presets;
    use crate::building::shipyard::{lay, plan_cells};
    let preset = Presets::shipped().yard("shipyard").unwrap().clone();
    let patch = flat_patch(14);
    let laid = lay(
        &preset,
        &plan_cells(&patch, &preset, patch.keys[0], 0).unwrap(),
    )
    .unwrap();
    let edges = laid.gate_edges();
    assert!(edges.len() >= 5, "{}", edges.len());
    let seaward: BTreeSet<u32> = laid.layout.seaward.iter().map(|&c| laid.key(c)).collect();
    let mouth: BTreeSet<u32> = laid.mouth().into_iter().collect();
    for (a, b) in &edges {
        assert!(seaward.contains(a) && mouth.contains(b));
    }
    assert_eq!(closed_edges(&laid, true, Works::Shut).len(), edges.len());
    assert_eq!(closed_edges(&laid, true, Works::Drain).len(), edges.len());
    assert!(closed_edges(&laid, true, Works::Flood).is_empty());
    assert!(closed_edges(&laid, true, Works::Open).is_empty());
    assert!(closed_edges(&laid, false, Works::Shut).is_empty());
    let plan = ShipyardPlan {
        preset: "shipyard".into(),
        sea: 200,
        ground: BTreeMap::new(),
    };
    assert_eq!(basin_cells(&preset, &plan, &laid).len(), 50 * 7);
    let dock = Dock {
        works: Works::Drain,
        gantry_cm: Some([120, -40]),
    };
    let text = ron::to_string(&dock).unwrap();
    assert_eq!(ron::from_str::<Dock>(&text).unwrap(), dock);
    let parked: Dock = ron::from_str("(works: Shut)").unwrap();
    assert_eq!(parked, Dock::default());
}
