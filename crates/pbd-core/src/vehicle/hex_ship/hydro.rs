//! A hex ship's numbers, solved from its cells as the M23 builder solves
//! them (`vehicle-yards` design 3; power from `steer-and-sail` decision 4).
//!
//! Heights are in layers from layer 0 (1 m each); lengths along and across
//! the ship from [`ShipCell::x`] and [`ShipCell::z`]; masses in tonnes.

use super::{
    Block, CELL_AREA, CELL_R, CELL_W, HEX_SECOND_MOMENT, SEA_T_PER_M3, ShipCell, ShipConfig,
    ShipDesign,
};
use crate::gravity::SURFACE_GRAVITY_MPS2_PER_G;
use std::collections::{BTreeMap, BTreeSet};

/// A closed run of hold, cabin, hatch, mast and machinery cells, and the
/// height (layers) at which the sea first gets into it.
#[derive(Clone, Debug, PartialEq)]
pub struct Compartment {
    pub cells: Vec<ShipCell>,
    /// `f64::INFINITY` when nothing opens it.
    pub opens_at: f64,
}

/// Every compartment, and which one each of their cells is in.
pub fn compartments(
    config: &ShipConfig,
    design: &ShipDesign,
) -> (Vec<Compartment>, BTreeMap<ShipCell, usize>) {
    let kind = |c: ShipCell| design.at(c).map(|b| config.kind(b));
    let enclosed = |c: ShipCell| kind(c).is_some_and(|k| k.enclosed());
    let solid = |c: ShipCell| kind(c).is_some_and(|k| k.solid());
    let mut of = BTreeMap::new();
    let mut comps = Vec::new();
    for &start in design.cells.keys() {
        if !enclosed(start) || of.contains_key(&start) {
            continue;
        }
        let index = comps.len();
        let mut comp = Compartment {
            cells: Vec::new(),
            opens_at: f64::INFINITY,
        };
        of.insert(start, index);
        let mut stack = vec![start];
        while let Some(cell) = stack.pop() {
            comp.cells.push(cell);
            // A side opens it at its cell's foot and a top at the cell
            // above's foot. What is under it never opens it, as on the page.
            let mut around: Vec<(ShipCell, Option<f64>)> = cell
                .around()
                .into_iter()
                .map(|n| (n, Some(cell.layer as f64)))
                .collect();
            around.push((cell.up(1), Some(cell.layer as f64 + 1.0)));
            around.push((cell.up(-1), None));
            for (next, opens) in around {
                if enclosed(next) {
                    if let std::collections::btree_map::Entry::Vacant(e) = of.entry(next) {
                        e.insert(index);
                        stack.push(next);
                    }
                } else if let (false, Some(at)) = (solid(next), opens) {
                    comp.opens_at = comp.opens_at.min(at);
                }
            }
        }
        comps.push(comp);
    }
    (comps, of)
}

/// How many of each powered block, and what they make.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Machinery {
    pub oar_benches: u32,
    pub boilers: u32,
    pub turbines: u32,
    pub coal_bunkers: u32,
    pub diesels: u32,
    pub oil_tanks: u32,
    pub reactors: u32,
    pub batteries: u32,
    pub motors: u32,
    pub propellers: u32,
    pub funnels: u32,
}

impl Machinery {
    pub fn any_engine_part(&self) -> bool {
        self.boilers + self.reactors + self.diesels + self.motors + self.turbines + self.propellers
            > 0
    }

    pub fn engines(&self) -> u32 {
        self.boilers + self.reactors + self.diesels + self.motors
    }
}

/// Everything the builder shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hydro {
    pub cells: usize,
    /// t.
    pub mass_t: f64,
    /// The centre of mass, layers above layer 0's foot.
    pub kg: f64,
    /// The centre of mass along the ship, m.
    pub xg: f64,
    pub sinks: bool,
    /// The waterline, layers above layer 0's foot.
    pub waterline: f64,
    /// From the waterline down to the lowest cell's foot, m.
    pub draft_m: f64,
    pub compartments: usize,
    pub flooded: usize,
    /// The cells that float the ship at the solved waterline.
    pub buoyant: BTreeSet<ShipCell>,
    /// Displaced volume, m^3.
    pub displaced_m3: f64,
    /// The centre of buoyancy, layers.
    pub kb: f64,
    /// Waterplane area, m^2, and its second moment about the centreline.
    pub waterplane_m2: f64,
    pub waterplane_m4: f64,
    pub bm: f64,
    /// Metacentric height, m: above 0.5 stiff, 0 to 0.5 tender, below 0 she
    /// capsizes.
    pub gm: f64,
    /// Waterline length, m.
    pub waterline_length_m: f64,
    /// Length overall of the solid cells, m.
    pub length_m: f64,
    pub rows: i32,
    pub beam_m: f64,
    /// Where the sea first comes aboard, layers.
    pub sheer: f64,
    pub freeboard_m: f64,
    pub main_deck: i32,
    /// Sail cells hung from a mast above the main deck.
    pub hung_sails: BTreeSet<ShipCell>,
    pub sail_cells: usize,
    pub sail_area_m2: f64,
    pub hull_speed: f64,
    pub sail_ratio: f64,
    pub reach_speed: f64,
    pub hold_m3: f64,
    pub berths: u32,
    pub machinery: Machinery,
    pub shaft_kw: f64,
    pub row_kw: f64,
    pub power_kw: f64,
    /// Hours at full power; infinite with only oars or no fuel limit.
    pub endurance_h: f64,
    /// Wetted area, m^2.
    pub wetted_m2: f64,
    /// Top speed under power, m/s.
    pub top_speed: f64,
    pub range_km: f64,
    pub level: u8,
}

impl Hydro {
    /// The hull's resistance at `v` m/s, N: skin friction, climbing a wall
    /// past nine tenths of hull speed.
    pub fn resistance(&self, config: &ShipConfig, v: f64) -> f64 {
        let wall = (v / (0.9 * self.hull_speed)).powi(4).max(1.0);
        0.5 * 1025.0 * config.power.friction * self.wetted_m2 * v * v * wall
    }
}

fn bisect(mut lo: f64, mut hi: f64, steps: usize, below: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..steps {
        let mid = (lo + hi) / 2.0;
        if below(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

/// Solve a design's numbers.
pub fn solve(config: &ShipConfig, design: &ShipDesign) -> Hydro {
    let mut s = Hydro {
        cells: design.cells.len(),
        ..Hydro::default()
    };
    let Some((lo_layer, hi_layer)) = design.layers() else {
        return s;
    };
    let top = (hi_layer + 1) as f64;
    let kind = |c: ShipCell| design.at(c).map(|b| config.kind(b));
    let solid = |c: ShipCell| kind(c).is_some_and(|k| k.solid());
    let enclosed = |c: ShipCell| kind(c).is_some_and(|k| k.enclosed());

    let (mut mass, mut mk, mut mx) = (0.0, 0.0, 0.0);
    for (&c, &b) in &design.cells {
        let m = config.spec(b).mass_t;
        mass += m;
        mk += m * (c.layer as f64 + 0.5);
        mx += m * c.x();
    }
    s.mass_t = mass;
    s.kg = if mass > 0.0 { mk / mass } else { 0.0 };
    s.xg = if mass > 0.0 { mx / mass } else { 0.0 };

    // The waterline, flooding every compartment whose opening it covers and
    // solving again until none more floods.
    let (comps, of) = compartments(config, design);
    let mut flooded = BTreeSet::new();
    let buoyant_now = |flooded: &BTreeSet<usize>| -> Vec<ShipCell> {
        design
            .cells
            .keys()
            .copied()
            .filter(|&c| solid(c) || (enclosed(c) && !flooded.contains(&of[&c])))
            .collect()
    };
    let mut buoyant = buoyant_now(&flooded);
    let mut d = 0.0;
    for _ in 0..8 {
        buoyant = buoyant_now(&flooded);
        let held = |h: f64| {
            buoyant
                .iter()
                .map(|c| (h - c.layer as f64).clamp(0.0, 1.0))
                .sum::<f64>()
                * CELL_AREA
                * SEA_T_PER_M3
        };
        if held(top) < mass {
            s.sinks = true;
            d = top;
            break;
        }
        d = bisect(lo_layer.min(0) as f64, top, 50, |h| held(h) < mass);
        let mut changed = false;
        for (i, comp) in comps.iter().enumerate() {
            if !flooded.contains(&i) && comp.opens_at < d {
                flooded.insert(i);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    s.waterline = d;
    s.compartments = comps.len();
    s.flooded = flooded.len();
    s.draft_m = d - lo_layer as f64;
    let volume = mass / SEA_T_PER_M3;
    s.displaced_m3 = volume;
    let kb: f64 = buoyant
        .iter()
        .map(|c| {
            let sub = (d - c.layer as f64).clamp(0.0, 1.0);
            sub * CELL_AREA * (c.layer as f64 + sub / 2.0)
        })
        .sum();
    s.kb = if volume > 0.0 { kb / volume } else { 0.0 };
    let wl = (d.floor() as i32).min(hi_layer);
    let plane: Vec<ShipCell> = buoyant.iter().copied().filter(|c| c.layer == wl).collect();
    s.waterplane_m2 = plane.len() as f64 * CELL_AREA;
    let zbar = if plane.is_empty() {
        0.0
    } else {
        plane.iter().map(|c| c.z()).sum::<f64>() / plane.len() as f64
    };
    s.waterplane_m4 = plane
        .iter()
        .map(|c| CELL_AREA * (c.z() - zbar).powi(2) + HEX_SECOND_MOMENT)
        .sum();
    s.bm = if volume > 0.0 {
        s.waterplane_m4 / volume
    } else {
        0.0
    };
    s.gm = s.kb + s.bm - s.kg;
    let span = |xs: &mut dyn Iterator<Item = f64>| -> Option<f64> {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for x in xs {
            lo = lo.min(x);
            hi = hi.max(x);
        }
        (lo <= hi).then_some(hi - lo + CELL_W)
    };
    s.waterline_length_m = span(&mut plane.iter().map(|c| c.x())).unwrap_or(0.0);
    let solids: Vec<ShipCell> = design.cells.keys().copied().filter(|&c| solid(c)).collect();
    s.length_m = span(&mut solids.iter().map(|c| c.x())).unwrap_or(0.0);
    s.rows = match (
        solids.iter().map(|c| c.r).min(),
        solids.iter().map(|c| c.r).max(),
    ) {
        (Some(lo), Some(hi)) => hi - lo + 1,
        _ => 0,
    };
    s.beam_m = if s.rows > 0 {
        (s.rows - 1) as f64 * 1.5 * CELL_R + 2.0 * CELL_R
    } else {
        0.0
    };

    // Freeboard: the lowest place the sea gets in, a side's open top (the
    // sheer) or a compartment's opening.
    let open = |c: ShipCell| !solid(c) && !enclosed(c);
    let mut sheer = f64::INFINITY;
    for &c in &solids {
        if open(c.up(1)) && c.around().into_iter().any(open) {
            sheer = sheer.min(c.layer as f64 + 1.0);
        }
    }
    for comp in &comps {
        sheer = sheer.min(comp.opens_at);
    }
    s.sheer = sheer;
    s.freeboard_m = sheer - d;

    // The main deck is the layer with the most deck cells.
    let mut best = (0, lo_layer);
    for layer in lo_layer..=hi_layer {
        let n = design
            .cells
            .iter()
            .filter(|(c, b)| c.layer == layer && **b == Block::Deck)
            .count();
        if n > best.0 {
            best = (n, layer);
        }
    }
    s.main_deck = best.1;

    // Sails hang from a mast through other sail cells on their layer.
    let mut hung = BTreeSet::new();
    for layer in s.main_deck + 1..=hi_layer {
        let mut stack: Vec<ShipCell> = design
            .cells
            .iter()
            .filter(|(c, b)| c.layer == layer && **b == Block::Mast)
            .map(|(c, _)| *c)
            .collect();
        let mut seen: BTreeSet<ShipCell> = stack.iter().copied().collect();
        while let Some(c) = stack.pop() {
            for n in c.around() {
                if design.at(n) == Some(Block::Sail) && seen.insert(n) {
                    hung.insert(n);
                    stack.push(n);
                }
            }
        }
    }
    s.sail_cells = design.cells.values().filter(|b| **b == Block::Sail).count();
    s.sail_area_m2 = hung.len() as f64 * CELL_W;
    s.hung_sails = hung;
    let g = SURFACE_GRAVITY_MPS2_PER_G;
    s.hull_speed = (g * s.waterline_length_m / std::f64::consts::TAU).sqrt();
    s.sail_ratio = if volume > 0.0 {
        s.sail_area_m2 / volume.powf(2.0 / 3.0)
    } else {
        0.0
    };
    s.reach_speed = s.hull_speed * (s.sail_ratio / config.full_sail_ratio).min(1.0);
    let count = |b: Block| design.cells.values().filter(|x| **x == b).count() as u32;
    s.hold_m3 = count(Block::Hold) as f64 * CELL_AREA;
    s.berths = design.cells.values().map(|b| config.spec(*b).berths).sum();

    // Power.
    let n = Machinery {
        oar_benches: count(Block::OarBench),
        boilers: count(Block::Boiler),
        turbines: count(Block::Turbine),
        coal_bunkers: count(Block::CoalBunker),
        diesels: count(Block::Diesel),
        oil_tanks: count(Block::OilTank),
        reactors: count(Block::Reactor),
        batteries: count(Block::Battery),
        motors: count(Block::Motor),
        propellers: count(Block::Propeller),
        funnels: count(Block::Funnel),
    };
    s.machinery = n;
    let p = &config.power;
    let steam = (n.boilers as f64 * p.boiler_kw + n.reactors as f64 * p.reactor_kw)
        .min(n.turbines as f64 * p.turbine_kw);
    let diesel = n.diesels as f64 * p.diesel_kw;
    let electric = if n.batteries > 0 {
        n.motors as f64 * p.motor_kw
    } else {
        0.0
    };
    s.shaft_kw = if n.propellers > 0 {
        (steam + diesel + electric).min(n.propellers as f64 * p.propeller_kw)
    } else {
        0.0
    };
    s.row_kw = n.oar_benches as f64 * p.oar_bench_kw;
    s.power_kw = s.shaft_kw + s.row_kw;
    let mut ends = Vec::new();
    if n.boilers > 0 && steam > 0.0 {
        ends.push(
            n.coal_bunkers as f64 * p.coal_per_bunker_t
                / (p.coal_t_per_kwh * n.boilers as f64 * p.boiler_kw),
        );
    }
    if n.reactors > 0 && steam > 0.0 {
        ends.push(p.reactor_hours);
    }
    if diesel > 0.0 && n.propellers > 0 {
        ends.push(n.oil_tanks as f64 * p.oil_per_tank_t / (p.oil_t_per_kwh * diesel));
    }
    if electric > 0.0 && n.propellers > 0 {
        ends.push(n.batteries as f64 * p.battery_kwh / electric);
    }
    s.endurance_h = if s.shaft_kw > 0.0 {
        ends.iter().copied().fold(f64::INFINITY, f64::min)
    } else if s.row_kw > 0.0 {
        f64::INFINITY
    } else {
        0.0
    };

    // Wetted area: the submerged faces of the buoyant cells.
    let buoyant_set: BTreeSet<ShipCell> = buoyant.iter().copied().collect();
    let mut wetted = 0.0;
    for &c in &buoyant {
        let sub = (d - c.layer as f64).clamp(0.0, 1.0);
        if sub <= 0.0 {
            continue;
        }
        if !buoyant_set.contains(&c.up(-1)) {
            wetted += CELL_AREA;
        }
        for n in c.around() {
            if !buoyant_set.contains(&n) {
                wetted += CELL_R * sub;
            }
        }
    }
    s.wetted_m2 = wetted;
    s.buoyant = buoyant_set;
    if s.power_kw > 0.0 && wetted > 0.0 && !s.sinks {
        let push = s.power_kw * 1000.0 * p.efficiency;
        let top = bisect(0.0, 40.0, 40, |v| s.resistance(config, v) * v < push);
        s.top_speed = top;
    }
    s.range_km = if s.endurance_h.is_finite() {
        s.top_speed * s.endurance_h * 3.6
    } else {
        f64::INFINITY
    };
    s.level = design
        .cells
        .values()
        .map(|b| config.spec(*b).level)
        .max()
        .unwrap_or(0)
        .max(if s.sail_area_m2 > 0.0 { 2 } else { 0 });
    s
}
