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

/// Edges closed at every layer of the row.
fn all<const N: usize>(edges: [(u32, u32); N]) -> Closed {
    edges.into_iter().map(|e| (e, (0, L as u16))).collect()
}

/// `vehicle-yards` design 11, "Only the dock's own layers are walled": an
/// edge closed across a span holds water at exactly its layers, and is
/// open ground under and over it.
#[test]
fn a_barrier_spans_exactly_its_layers() {
    let mut closed = Closed::new();
    close(&mut closed, edge(5, 4), (10, 14));
    assert!(crosses(&closed, 4, 5, 9), "under the floor: open");
    for layer in 10..14 {
        assert!(!crosses(&closed, 4, 5, layer), "layer {layer} walled");
        assert!(!crosses(&closed, 5, 4, layer), "either way round");
    }
    assert!(crosses(&closed, 4, 5, 14), "over the coping: open");
    assert!(crosses(&closed, 5, 6, 12), "another edge: open");
    // A second barrier on the same edge widens it to cover both.
    close(&mut closed, edge(4, 5), (8, 11));
    assert!(!crosses(&closed, 4, 5, 8));
    assert!(crosses(&closed, 4, 5, 7));
    assert!(!crosses(&closed, 4, 5, 13));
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
    let closed: Closed = if works.passes() {
        Closed::new()
    } else {
        all([edge(MOUTH, *BASIN.start())])
    };
    let mut gated = Gated {
        grid: row,
        closed: &closed,
        key: |at| (col(at), (at % L) as usize),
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

/// The sluices let `rate` cells a second in for `secs` seconds, in tenths
/// as frames take it: the lowest dry basin cells first. The cells let in.
fn sluice(row: &mut Row, rate: f32, secs: u32) -> usize {
    let mut carry = 0.0;
    let mut n = 0;
    for _ in 0..secs * 10 {
        let k = pumped(rate, 0.1, &mut carry);
        let dry: Vec<(u32, u16)> = row
            .basin()
            .into_iter()
            .filter(|&(c, l)| !row.cells[&id(c, l)].is_liquid())
            .collect();
        for (c, l) in fill(dry, k) {
            row.cells.insert(id(c, l), Cell::Source);
            n += 1;
        }
    }
    n
}

/// Design 16 (the owner: "water must fill before the doors open, so we
/// should have a system that gradually lets water in"): Flood lets the sea
/// in a metered few cells a second, the floor first, the gate still holding
/// the rule's own flow; the gate opens only on a basin full to the sea's
/// level, and shuts again with it still flooded.
#[test]
fn flood_fills_the_basin_gradually_to_the_seas_level() {
    let mut row = Row::new();
    settle(&mut row, Works::Shut);
    let works = act(true, Works::Shut, row.water(), Action::OpenGate);
    assert_eq!(works, Err(Refused::FloodFirst), "not before it is flooded");
    let works = act(true, Works::Shut, row.water(), Action::Flood).unwrap();
    // The rule alone brings nothing in: the sluices are metered.
    settle(&mut row, works);
    assert!(row.water().dry(), "the gate holds while flooding");
    // Two seconds at five a second: ten cells, the floor's first.
    assert_eq!(sluice(&mut row, 5.0, 2), 10);
    assert_eq!(row.water().wet, 10);
    for c in BASIN {
        assert!(row.cells[&id(c, FLOOR)].is_liquid(), "the floor first");
        assert!(!row.cells[&id(c, SEA - 1)].is_liquid());
    }
    assert_eq!(state(works, row.water()), State::Flooding);
    assert_eq!(
        act(true, works, row.water(), Action::OpenGate),
        Err(Refused::FloodFirst),
        "part full: the gate stays shut"
    );
    settle(&mut row, works);
    assert_eq!(row.water().wet, 10, "the rule neither adds nor takes");
    // Two more seconds fill it, and the sluices stop at the sea's level.
    assert_eq!(sluice(&mut row, 5.0, 4), 10);
    assert_eq!(row.water(), FULL);
    for c in BASIN {
        assert_eq!(row.cells[&id(c, SEA)], Cell::Air, "level with the sea");
    }
    assert_eq!(state(works, row.water()), State::Flooded);
    let works = act(true, works, row.water(), Action::OpenGate).unwrap();
    settle(&mut row, works);
    assert_eq!(row.water(), FULL);
    assert_eq!(state(works, row.water()), State::GateOpen);
    let works = act(true, works, row.water(), Action::ShutGate).unwrap();
    settle(&mut row, works);
    assert_eq!(state(works, row.water()), State::Flooded, "stays flooded");
}

/// Design 16: the powered pump needs a share. With nothing at it, it takes
/// nothing and the panel says so; a mechanical source takes the powered
/// rate by its share; a hand at the pump works it by strokes, not a rate.
#[test]
fn the_pump_needs_a_hand_or_power() {
    let rates = PumpRates {
        hand_strokes_per_layer: 24,
        powered: 4.0,
    };
    let none = PumpDrive::default();
    let hand = PumpDrive {
        hand: true,
        ..PumpDrive::default()
    };
    let half = PumpDrive {
        share: 0.5,
        ..PumpDrive::default()
    };
    let full = PumpDrive {
        share: 1.0,
        ..PumpDrive::default()
    };
    assert_eq!(pump_rate(rates, none), 0.0);
    assert_eq!(pump_rate(rates, hand), 0.0, "a hand works by strokes");
    assert_eq!(pump_rate(rates, half), 2.0);
    assert_eq!(pump_rate(rates, full), 4.0);
    for bad in [-1.0, f32::NAN, 3.0] {
        let r = pump_rate(
            rates,
            PumpDrive {
                share: bad,
                ..PumpDrive::default()
            },
        );
        assert!((0.0..=4.0).contains(&r), "{bad}: {r}");
    }
    assert!(needs_work(Works::Drain, PART, rates, none));
    assert!(!needs_work(Works::Drain, PART, rates, hand));
    assert!(!needs_work(Works::Drain, PART, rates, half));
    assert!(!needs_work(Works::Drain, DRY, rates, none), "nothing to do");
    assert!(!needs_work(Works::Shut, PART, rates, none), "not told to");
    assert!(tr("dock.needs_work").to_string().ends_with("to pump"));
    // A second with nothing at the pump takes nothing.
    let mut carry = 0.0;
    assert_eq!(pumped(pump_rate(rates, none), 1.0, &mut carry), 0);
}

/// Design 17: a stroke lifts a layer's cells over the strokes a layer
/// takes; whole cells come out, the part carried to the next stroke, so
/// a layer's strokes lift exactly its cells.
#[test]
fn a_stroke_lifts_a_set_volume() {
    assert_eq!(stroke_cells(50, 25), 2.0);
    assert_eq!(stroke_cells(50, 0), 0.0, "no strokes set: nothing");
    assert_eq!(stroke_cells(0, 24), 0.0);
    let per = stroke_cells(50, 24);
    let mut carry = 0.0;
    let mut cells = 0;
    for _ in 0..24 {
        cells += stroked(1, per, &mut carry);
    }
    assert_eq!(cells, 50, "a layer's strokes lift the layer");
    assert!(carry < 1e-3, "{carry}");
    // Three strokes landed in one frame lift what three apart would.
    let mut a = 0.0;
    let mut b = 0.0;
    let one: usize = (0..3).map(|_| stroked(1, 2.5, &mut a)).sum();
    assert_eq!(one, stroked(3, 2.5, &mut b));
    assert_eq!(stroked(0, 2.5, &mut b), 0);
}

/// Design 17: a hand stroke is refused only for real reasons, the gate
/// open to the sea ("Shut the gate first") or a dry basin ("The dock is
/// dry"); otherwise it drains, whatever the works were told before.
#[test]
fn a_hand_stroke_is_refused_only_for_real_reasons() {
    assert_eq!(
        hand_stroke(false, Works::Shut, FULL),
        Err(Refused::Unfinished)
    );
    assert_eq!(
        hand_stroke(true, Works::Open, FULL),
        Err(Refused::ShutFirst)
    );
    assert_eq!(hand_stroke(true, Works::Shut, DRY), Err(Refused::Dry));
    assert_eq!(hand_stroke(true, Works::Drain, DRY), Err(Refused::Dry));
    for works in [Works::Shut, Works::Flood, Works::Drain] {
        assert_eq!(
            hand_stroke(true, works, PART),
            Ok(Works::Drain),
            "{works:?}"
        );
        assert_eq!(
            hand_stroke(true, works, FULL),
            Ok(Works::Drain),
            "{works:?}"
        );
    }
    assert_eq!(Refused::ShutFirst.text().to_string(), "Shut the gate first");
    assert_eq!(Refused::Dry.text().to_string(), "The dock is dry");
}

/// Design 17: strokes empty the basin layer by layer from the top, the
/// readout's layer count falling one a layer's strokes, and a 7-deep
/// shipped basin takes a minute or two at the hammer's beat.
#[test]
fn strokes_drop_the_level_layer_by_layer() {
    let mut row = Row::new();
    sluice(&mut row, 5.0, 4);
    assert!(row.water().full());
    let layers = usize::from(SEA - FLOOR);
    let layer_cells = row.basin().len() / layers;
    assert_eq!(wet_layers(row.wet()), layers);
    let per = stroke_cells(layer_cells, 4);
    let mut carry = 0.0;
    for gone in 1..=layers {
        for _ in 0..4 {
            let n = stroked(1, per, &mut carry);
            for (c, l) in pump(row.wet(), n) {
                row.cells.insert(id(c, l), Cell::Air);
            }
        }
        assert_eq!(wet_layers(row.wet()), layers - gone, "layer {gone}");
        for c in BASIN {
            assert!(!row.cells[&id(c, SEA - gone as u16)].is_liquid());
        }
    }
    assert!(row.water().dry());
    assert_eq!(
        hand_stroke(true, Works::Drain, row.water()),
        Err(Refused::Dry)
    );
    // The pumped cells are not renewed by the rule behind a shut gate.
    settle(&mut row, Works::Drain);
    assert!(row.water().dry());
    // The shipped basin (the owner, 2026-12-05: "each lever pull should
    // drain a layer"): a pull a layer, so the 7-deep basin is 7 pulls.
    let preset = crate::building::presets::Presets::shipped()
        .yard("shipyard")
        .unwrap()
        .clone();
    assert_eq!(preset.hand_strokes_per_layer, 1);
    assert_eq!(stroke_cells(50, preset.hand_strokes_per_layer), 50.0);
    assert!(preset.lever_down_s > 0.0 && preset.lever_rise_s > 0.0);
}
/// Design 17 (the owner: "hold pump to squeeze the pump down, let go of F
/// for the lever to go up and press F again"): a press holds the lever
/// down to one stroke; holding on gives no more; a release lets it rise and
/// re-arms it; a press before it is fully up pushes down from where it is.
#[test]
fn a_stroke_needs_a_press_a_release_and_a_press() {
    let (down_s, rise_s, dt) = (0.35, 0.25, 0.05);
    let mut lever = PumpLever::default();
    let mut strokes = 0;
    // Held for three seconds: one stroke, the lever at the bottom.
    for _ in 0..60 {
        strokes += u32::from(lever.step(true, dt, down_s, rise_s));
    }
    assert_eq!(strokes, 1, "holding gives one stroke");
    assert_eq!(lever.down, 1.0);
    // Let go a tenth of a second: part way up, armed again.
    for _ in 0..2 {
        assert!(!lever.step(false, dt, down_s, rise_s));
    }
    assert!(
        lever.armed && lever.down > 0.5 && lever.down < 1.0,
        "{lever:?}"
    );
    // Pressed again from there: down sooner than from the top.
    let mut frames = 0;
    while !lever.step(true, dt, down_s, rise_s) {
        frames += 1;
        assert!(frames < 7, "from where it is");
    }
    assert!(frames < 6, "{frames}");
    // Let go fully: up again in its rise time.
    for _ in 0..6 {
        lever.step(false, dt, down_s, rise_s);
    }
    assert_eq!(lever.down, 0.0);
    // Press, release, press, release...: one stroke a cycle.
    let mut n = 0;
    for _ in 0..10 {
        for _ in 0..8 {
            n += u32::from(lever.step(true, dt, down_s, rise_s));
        }
        for _ in 0..6 {
            n += u32::from(lever.step(false, dt, down_s, rise_s));
        }
    }
    assert_eq!(n, 10);
}

/// The gauge: the basin's layers holding water over its layers.
#[test]
fn the_gauge_reads_the_wet_layers() {
    assert_eq!(gauge(7, 7), 1.0);
    assert_eq!(gauge(0, 7), 0.0);
    assert!((gauge(6, 7) - 6.0 / 7.0).abs() < 1e-6);
    assert_eq!(gauge(9, 7), 1.0, "never over full");
    assert_eq!(gauge(3, 0), 0.0);
    let mut row = Row::new();
    sluice(&mut row, 5.0, 2);
    let layers = usize::from(SEA - FLOOR);
    assert_eq!(gauge(wet_layers(row.wet()), layers), 0.5, "two of four");
}

/// The shipped shipyard's rates: the sluices and a mill's whole share each
/// above zero, and the hand's strokes set.
#[test]
fn the_shipped_rates_are_ordered() {
    let preset = crate::building::presets::Presets::shipped()
        .yard("shipyard")
        .unwrap()
        .clone();
    let r = preset.pump_rates();
    assert!(r.hand_strokes_per_layer > 0 && r.powered > 0.0, "{r:?}");
    assert!(preset.fill_cells_per_s > 0.0);
}
/// Drain takes four cells a second, the highest first, until the basin is
/// dry; the rule, not queued by the pump, never renews what it took.
#[test]
fn drain_empties_the_basin_at_its_rate_highest_first() {
    let mut row = Row::new();
    sluice(&mut row, 5.0, 4);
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
    assert_eq!(
        closed_edges(&laid, true, Works::Shut, (0, 1)).len(),
        edges.len()
    );
    assert_eq!(
        closed_edges(&laid, true, Works::Drain, (0, 1)).len(),
        edges.len()
    );
    assert_eq!(
        closed_edges(&laid, true, Works::Flood, (0, 1)).len(),
        edges.len(),
        "flooding through the sluices, the gate holds (design 16)"
    );
    assert!(closed_edges(&laid, true, Works::Open, (0, 1)).is_empty());
    assert!(closed_edges(&laid, false, Works::Shut, (0, 1)).is_empty());
    let plan = ShipyardPlan {
        preset: "shipyard".into(),
        sea: 200,
        ground: BTreeMap::new(),
    };
    assert_eq!(basin_cells(&preset, &plan, &laid).len(), 50 * 7);
    let dock = Dock {
        works: Works::Drain,
        gantry_cm: Some([120, -40]),
        gantry_hook_cm: Some(1450),
    };
    let text = ron::to_string(&dock).unwrap();
    assert_eq!(ron::from_str::<Dock>(&text).unwrap(), dock);
    let parked: Dock = ron::from_str("(works: Shut)").unwrap();
    assert_eq!(parked, Dock::default());
    // A record from before the hook moved reads with the hook unset.
    let old: Dock = ron::from_str("(works: Shut, gantry_cm: Some((120, -40)))").unwrap();
    assert_eq!(old.gantry_hook_cm, None);
}

#[test]
fn the_pump_works_once_it_the_gate_and_the_walls_stand() {
    use crate::building::shipyard::Part;
    use crate::building::{Piece, Shape};
    let piece = |cell: u32, part: Part| {
        Piece::new(
            "stone",
            Shape::Yard {
                cell,
                across: 0,
                layer: 200,
                part,
            },
        )
    };
    let pieces = [
        piece(1, Part::PumpHouse),
        piece(2, Part::Gate),
        piece(3, Part::DockWall),
        piece(4, Part::DockWall),
        piece(5, Part::KeelBlock),
        piece(6, Part::Scaffold),
        piece(7, Part::Office),
    ];
    let built = |n: &[usize]| -> BTreeMap<u64, Piece> {
        n.iter()
            .map(|&i| (pieces[i].id(), pieces[i].clone()))
            .collect()
    };
    assert_eq!(pump_ready(&pieces, &built(&[])), Err(Refused::Unfinished));
    assert_eq!(
        pump_ready(&pieces, &built(&[0, 2, 3])),
        Err(Refused::GateFirst)
    );
    assert_eq!(
        pump_ready(&pieces, &built(&[0, 1, 2])),
        Err(Refused::WallsFirst)
    );
    // Keel blocks, scaffolding and the office do not matter to the pump.
    assert_eq!(pump_ready(&pieces, &built(&[0, 1, 2, 3])), Ok(()));
    assert_eq!(
        Refused::GateFirst.text().to_string(),
        "Build the gate first"
    );
}

/// The row with the sea standing in the land's column too (a coping cell of
/// sand the sea reached and slumped, as at `yard-cp` 2026-12-05), settled
/// with `closed` as the barriers. The basin's water after.
fn settled_with_wet_coping(works: Works, closed: Closed) -> Water {
    let mut row = Row::new();
    for l in 1..SEA {
        row.cells.insert(id(9, l), Cell::Source);
    }
    row.joined = works.passes();
    let mut gated = Gated {
        grid: &mut row,
        closed: &closed,
        key: |at| (col(at), (at % L) as usize),
    };
    let mut queue = Queue::new();
    let ids: Vec<u32> = gated.grid.cells.keys().copied().collect();
    for at in ids {
        queue.touch(&gated, at);
    }
    queue.settle(&mut gated, Rules::default(), 400);
    assert!(queue.is_empty(), "the rule settles");
    row.water()
}

/// A fully built dock is watertight (owner, 2026-12-05: "leaky walls,
/// please fix so water never leaks into a fully built dock"): with the
/// gate shut and the dock wall built, a drained basin beside the sea on
/// both sides stays dry; open the gate and it floods; take the wall away
/// and the sea leaks in at that edge.
#[test]
fn a_built_dock_is_watertight_and_leaks_where_a_wall_is_missing() {
    let gate = edge(MOUTH, *BASIN.start());
    let wall = edge(*BASIN.end(), 9);
    let shut = settled_with_wet_coping(Works::Shut, all([gate, wall]));
    assert!(shut.dry(), "walls and shut gate: {shut:?}");
    let open = settled_with_wet_coping(Works::Open, all([wall]));
    assert!(open.full(), "the gate open: {open:?}");
    let leaky = settled_with_wet_coping(Works::Shut, all([gate]));
    assert!(!leaky.dry(), "no wall: the sea leaks in, {leaky:?}");
}

/// `vehicle-yards` design 23, the owner's holes under the waterline: the
/// pump lifts the water standing in holes dug under the basin's floor, one
/// to `SUMP_LAYERS` deep, after the basin's own (deepest last), and the dock
/// does not read dry while a hole holds water.
#[test]
fn the_pump_lifts_the_water_in_holes_under_the_floor() {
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
    let plan = ShipyardPlan {
        preset: "shipyard".into(),
        sea: 200,
        ground: BTreeMap::new(),
    };
    let floor = preset.floor(plan.sea);
    let sump = sump_cells(&preset, &plan, &laid);
    let basin = basin_cells(&preset, &plan, &laid);
    assert_eq!(sump.len(), 50 * usize::from(SUMP_LAYERS));
    assert!(
        sump.iter()
            .all(|&(_, l)| l < floor && l + SUMP_LAYERS >= floor)
    );
    let keys = laid.basin();
    // Holes 1 to 3 deep in the middle, at a wall's foot and at a corner
    // (the first and last basin cells), with the floor's lowest layer wet.
    let mut wet: Vec<(u32, u16)> = Vec::new();
    for (k, depth) in [(keys[0], 1u16), (keys[25], 2), (keys[49], 3)] {
        wet.extend((floor - depth..floor).map(|l| (k, l)));
    }
    wet.push((keys[10], floor));
    let all: BTreeSet<(u32, u16)> = basin.iter().chain(&sump).copied().collect();
    assert!(
        wet.iter().all(|c| all.contains(c)),
        "every hole is the pump's"
    );
    // Pumped one by one: the basin's cell first, then the holes top down.
    let mut left = wet.clone();
    let mut order = Vec::new();
    while !left.is_empty() {
        let next = pump(left.iter().copied(), 1);
        left.retain(|c| *c != next[0]);
        order.push(next[0]);
    }
    assert_eq!(order[0], (keys[10], floor));
    assert!(order.windows(2).all(|w| w[0].1 >= w[1].1), "{order:?}");
    // The water reads: a basin dry but for its holes is not dry, nor full.
    let dry_basin = Water {
        wet: 0,
        cells: basin.len(),
    };
    assert!(!with_sump(dry_basin, 6).dry());
    assert!(!with_sump(dry_basin, 10_000).full());
    assert!(with_sump(dry_basin, 0).dry());
    let part = Water {
        wet: 7,
        cells: basin.len(),
    };
    assert_eq!(
        with_sump(part, 6),
        part,
        "the basin's own water reads as it did"
    );
    assert_eq!(
        state(Works::Drain, with_sump(dry_basin, 6)),
        State::Draining
    );
}
