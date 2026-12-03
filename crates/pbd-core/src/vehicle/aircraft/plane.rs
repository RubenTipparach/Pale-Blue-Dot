//! A plane's, helicopter's or VTOL's numbers and checks, as the M24 page's
//! `stats` and `checks` work them out: mass and fuel, centre of mass and of
//! lift, stall speed, rotor thrust and hover margin, power, top speed,
//! range, span and length; then the checks a pilot would feel.

use super::{AircraftConfig, PlaneDesign, PlanePart, Verdict};
use crate::gravity::SURFACE_GRAVITY_MPS2_PER_G;
use std::collections::{BTreeMap, BTreeSet};

/// What kind of flyer it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plane,
    Helicopter,
    Vtol,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaneStats {
    pub cells: usize,
    pub fuel_kg: f64,
    pub mass_kg: f64,
    /// The centre of mass along the grid, cells (x + 0.5).
    pub cg: f64,
    pub wing_m2: f64,
    pub seats: u32,
    pub hold_kg: f64,
    pub gear: u32,
    pub floats: u32,
    pub weight_n: f64,
    /// Infinite with no wing.
    pub stall_m_s: f64,
    /// The wing's centre of lift along the grid; none without a wing.
    pub centre_of_lift: Option<f64>,
    pub thrust_n: f64,
    /// Rotor thrust over weight: 1.1 or more hovers.
    pub hover: f64,
    pub rotor_axis: Option<f64>,
    pub power_kw: f64,
    pub push_w: f64,
    pub span_cells: i32,
    pub frontal_m2: f64,
    pub drag_coefficient: f64,
    pub top_m_s: f64,
    pub cruise_m_s: f64,
    pub burn_kg_s: f64,
    pub range_km: f64,
    pub width_m: f64,
    pub length_m: f64,
    pub can_hover: bool,
    pub can_use_runway: bool,
}

impl PlaneStats {
    pub fn kind(&self) -> Kind {
        if self.wing_m2 == 0.0 && self.thrust_n > 0.0 {
            Kind::Helicopter
        } else if self.thrust_n > 0.0 {
            Kind::Vtol
        } else {
            Kind::Plane
        }
    }
}

/// What a filler part hangs from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Host {
    Body,
    Wing,
    Under,
    Free,
}

fn hosts(c: &AircraftConfig, d: &PlaneDesign) -> BTreeMap<(i32, i32), Host> {
    let (rows, mid) = (c.plane.rows, c.plane.mid);
    let core = |p: Option<PlanePart>| p.is_some_and(|p| p.core());
    let fill = |p: Option<PlanePart>| p.is_some_and(|p| p.fill());
    let slab = |p: Option<PlanePart>| p.is_some_and(|p| p.slab());
    let mut out = BTreeMap::new();
    for (&(x, y), &p) in &d.cells {
        if p.core() {
            out.insert((x, y), Host::Body);
            continue;
        }
        if p.slab() || p == PlanePart::TiltNacelle {
            out.insert((x, y), Host::Wing);
            continue;
        }
        let dir = (y - mid).signum();
        let mut wing = false;
        if dir != 0 {
            let mut yy = y + dir;
            while (0..rows).contains(&yy) {
                match d.at(x, yy) {
                    Some(PlanePart::Wing | PlanePart::TiltNacelle) => {
                        wing = true;
                        break;
                    }
                    None => break,
                    _ => {}
                }
                yy += dir;
            }
        }
        if wing {
            out.insert((x, y), Host::Wing);
            continue;
        }
        if p == PlanePart::Float {
            out.insert((x, y), Host::Under);
            continue;
        }
        let mut body = y == mid;
        if !body && dir != 0 {
            let mut yy = y - dir;
            while yy != mid - dir {
                let q = d.at(x, yy);
                if q.is_none() {
                    break;
                }
                if core(q) || (yy == mid && fill(q)) {
                    body = true;
                    break;
                }
                yy -= dir;
            }
        }
        if !body {
            body = core(d.at(x + 1, y)) || core(d.at(x - 1, y));
        }
        if body {
            out.insert((x, y), Host::Body);
            continue;
        }
        let near_slab = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|(dx, dy)| slab(d.at(x + dx, y + dy)));
        out.insert((x, y), if near_slab { Host::Wing } else { Host::Free });
    }
    out
}

fn thrust_of(air: f64, rotor_m: f64, power_kw: f64) -> f64 {
    (2.0 * air * std::f64::consts::PI * rotor_m * rotor_m).cbrt()
        * (power_kw * 1000.0).powf(2.0 / 3.0)
        * 0.8
}

pub fn stats(c: &AircraftConfig, d: &PlaneDesign) -> PlaneStats {
    let mut s = PlaneStats {
        cells: d.cells.len(),
        ..PlaneStats::default()
    };
    if d.is_empty() {
        return s;
    }
    let pc = &c.plane;
    let air = pc.air_kg_m3;
    let spec = |p: PlanePart| c.plane_spec(p);
    let sum = |f: &dyn Fn(PlanePart) -> f64| d.cells.values().map(|p| f(*p)).sum::<f64>();
    let count = |q: PlanePart| d.cells.values().filter(|p| **p == q).count() as f64;
    s.fuel_kg = sum(&|p| spec(p).fuel_kg);
    s.mass_kg = sum(&|p| spec(p).kg) + s.fuel_kg;
    s.cg = d
        .cells
        .iter()
        .map(|(&(x, _), &p)| (spec(p).kg + spec(p).fuel_kg) * (x as f64 + 0.5))
        .sum::<f64>()
        / s.mass_kg;
    s.wing_m2 = sum(&|p| spec(p).wing_m2);
    s.seats = d.cells.values().map(|p| spec(*p).seats).sum();
    s.hold_kg = sum(&|p| spec(p).hold_kg);
    s.gear = d.cells.values().map(|p| spec(*p).gear).sum();
    s.floats = d.cells.values().map(|p| spec(*p).float).sum();
    s.weight_n = s.mass_kg * SURFACE_GRAVITY_MPS2_PER_G;
    s.stall_m_s = if s.wing_m2 > 0.0 {
        (2.0 * s.weight_n / (air * s.wing_m2 * pc.cl_max)).sqrt()
    } else {
        f64::INFINITY
    };
    // The centre of lift: a quarter chord back from each wing row's leading
    // edge, weighted by chord.
    let (mut cl, mut cw) = (0.0, 0.0);
    for y in 0..pc.rows {
        let mut x = pc.cols - 1;
        while x >= 0 {
            if d.at(x, y) == Some(PlanePart::Wing) {
                let mut e = x;
                while e >= 0 && d.at(e, y) == Some(PlanePart::Wing) {
                    e -= 1;
                }
                let chord = (x - e) as f64;
                let le = (x + 1) as f64;
                cl += (le - chord / 4.0) * chord;
                cw += chord;
                x = e;
            } else {
                x -= 1;
            }
        }
    }
    s.centre_of_lift = (cw > 0.0).then(|| cl / cw);
    let rotors: Vec<((i32, i32), PlanePart)> = d
        .cells
        .iter()
        .filter(|(_, p)| spec(**p).rotor_m > 0.0)
        .map(|(k, p)| (*k, *p))
        .collect();
    let thrust = |p: PlanePart| thrust_of(air, spec(p).rotor_m, spec(p).power_kw);
    s.thrust_n = rotors.iter().map(|(_, p)| thrust(*p)).sum();
    s.hover = s.thrust_n / s.weight_n;
    s.rotor_axis = (!rotors.is_empty()).then(|| {
        rotors
            .iter()
            .map(|((x, _), p)| thrust(*p) * (*x as f64 + 0.5))
            .sum::<f64>()
            / s.thrust_n
    });
    s.power_kw = sum(&|p| spec(p).power_kw);
    let forward: Vec<PlanePart> = d
        .cells
        .values()
        .copied()
        .filter(|p| {
            matches!(
                p,
                PlanePart::PropEngine | PlanePart::Jet | PlanePart::TiltNacelle
            )
        })
        .collect();
    let pushers: Vec<PlanePart> = if forward.is_empty() {
        d.cells
            .values()
            .copied()
            .filter(|p| *p == PlanePart::RotorMast)
            .collect()
    } else {
        forward
    };
    s.push_w = pushers
        .iter()
        .map(|p| spec(*p).power_kw * 1000.0 * spec(*p).efficiency)
        .sum();
    // The body's cross-section, column by column.
    let h = hosts(c, d);
    let mut cols: BTreeMap<i32, (i32, i32)> = BTreeMap::new();
    for (&(x, y), host) in &h {
        if *host == Host::Body {
            let e = cols.entry(x).or_insert((i32::MAX, i32::MIN));
            e.0 = e.0.min(y);
            e.1 = e.1.max(y);
        }
    }
    let body_area = cols
        .values()
        .map(|(lo, hi)| {
            let n = (hi - lo + 1) as f64;
            (n * 0.95) * (0.55 + 0.45 * n.min(3.0))
        })
        .fold(0.0f64, f64::max)
        * 0.83;
    let ys: Vec<i32> = d
        .cells
        .iter()
        .filter(|(_, p)| p.slab() || **p == PlanePart::TiltNacelle)
        .map(|((_, y), _)| *y)
        .collect();
    s.span_cells = match (ys.iter().min(), ys.iter().max()) {
        (Some(lo), Some(hi)) => hi - lo + 1,
        _ => 0,
    };
    let masts = count(PlanePart::RotorMast);
    s.frontal_m2 = body_area
        + s.span_cells as f64 * 0.1
        + 0.1 * s.gear as f64
        + 0.15 * s.floats as f64
        + 0.6 * masts;
    s.drag_coefficient = if masts > 0.0 { 0.5 } else { 0.2 };
    s.top_m_s = if s.push_w > 0.0 {
        (2.0 * s.push_w / (air * s.drag_coefficient * s.frontal_m2)).cbrt()
    } else {
        0.0
    };
    s.cruise_m_s = 0.75 * s.top_m_s;
    s.burn_kg_s = sum(&|p| spec(p).power_kw * 0.6 * spec(p).fuel_kg_per_kwh) / 3600.0;
    s.range_km = if s.burn_kg_s > 0.0 {
        s.fuel_kg / s.burn_kg_s * s.cruise_m_s / 1000.0
    } else {
        0.0
    };
    let (mut z0, mut z1, mut x0, mut x1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (&(x, y), &p) in &d.cells {
        let r = spec(p).rotor_m;
        let zc = (y - pc.mid) as f64;
        let xc = x as f64 + 0.5;
        let along = if p == PlanePart::RotorMast { r } else { 0.0 };
        z0 = z0.min(zc - r.max(0.5));
        z1 = z1.max(zc + r.max(0.5));
        x0 = x0.min(xc - along.max(0.5));
        x1 = x1.max(xc + along.max(0.5));
    }
    s.width_m = z1 - z0;
    s.length_m = x1 - x0;
    s.can_hover = s.hover >= 1.1;
    s.can_use_runway = s.stall_m_s <= pc.runway_stall_m_s;
    s
}

/// One check's outcome, carrying its numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    Empty,
    Seats {
        count: u32,
    },
    NoCockpit,
    /// A cockpit looks straight at a part that blocks its view.
    CockpitBlocked {
        by: PlanePart,
    },
    Joined,
    Loose {
        count: u32,
    },
    Engines {
        kw: f64,
    },
    NoEngine,
    PropDiscBlocked,
    JetExhaustBlocked,
    Fuel {
        kg: f64,
    },
    NoFuel,
    Wheels {
        count: u32,
        skids: bool,
    },
    Floats {
        count: u32,
    },
    NothingToStandOn,
    Hovers {
        margin: f64,
    },
    Runway {
        stall_m_s: f64,
    },
    /// Stalls over the runway's limit; it can still go straight up.
    VerticalOnly {
        stall_m_s: f64,
        limit_m_s: f64,
    },
    CannotTakeOff {
        stall_m_s: f64,
        limit_m_s: f64,
    },
    RotorsTooWeak {
        margin: f64,
    },
    CannotFly,
    TailRotor,
    TailRotorTooClose,
    NoTailRotor,
    Contrarotating {
        masts: u32,
    },
    NacellePairs {
        count: u32,
    },
    NacelleUnpaired,
    Balanced {
        ahead_m: f64,
    },
    TailHeavy {
        behind_m: f64,
    },
    NoseHeavy {
        ahead_m: f64,
    },
    HangsLevel {
        off_m: f64,
    },
    TipsOver {
        off_m: f64,
        ahead: bool,
    },
    Ailerons {
        count: u32,
    },
    NoAileron,
    Elevators {
        count: u32,
    },
    NoElevator,
    Rudders {
        count: u32,
    },
    NoRudder,
    FitsDoor {
        width_m: f64,
        door_m: f64,
    },
    TooWide {
        width_m: f64,
        door_m: f64,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaneChecks {
    pub results: Vec<(Verdict, Check)>,
    pub bad: BTreeSet<(i32, i32)>,
    pub stats: PlaneStats,
}

impl PlaneChecks {
    pub fn passes(&self) -> bool {
        !self.results.iter().any(|(v, _)| *v == Verdict::No)
    }

    pub fn failing(&self) -> impl Iterator<Item = &Check> {
        self.results
            .iter()
            .filter(|(v, _)| *v == Verdict::No)
            .map(|(_, c)| c)
    }

    pub fn has(&self, c: &Check) -> bool {
        self.results.iter().any(|(_, x)| x == c)
    }
}

/// The control surfaces: the trailing cell of each side's two outermost
/// wing rows (ailerons), the tailplane cells (elevator), the fin cells
/// (rudder).
pub fn surfaces(
    c: &AircraftConfig,
    d: &PlaneDesign,
) -> (Vec<(i32, i32)>, Vec<(i32, i32)>, Vec<(i32, i32)>) {
    let mid = c.plane.mid;
    let mut ail = Vec::new();
    for side in [-1, 1] {
        let mut ys: Vec<i32> = d
            .cells
            .iter()
            .filter(|((_, y), p)| **p == PlanePart::Wing && (y - mid).signum() == side)
            .map(|((_, y), _)| *y)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        // Outermost first.
        if side < 0 {
            ys.sort();
        } else {
            ys.sort_by(|a, b| b.cmp(a));
        }
        for y in ys.into_iter().take(2) {
            if let Some(x) = d
                .cells
                .iter()
                .filter(|((_, yy), p)| *yy == y && **p == PlanePart::Wing)
                .map(|((x, _), _)| *x)
                .min()
            {
                ail.push((x, y));
            }
        }
    }
    let of = |q: PlanePart| {
        d.cells
            .iter()
            .filter(|(_, p)| **p == q)
            .map(|(k, _)| *k)
            .collect::<Vec<_>>()
    };
    (ail, of(PlanePart::Tailplane), of(PlanePart::Fin))
}

pub fn check(c: &AircraftConfig, d: &PlaneDesign) -> PlaneChecks {
    let s = stats(c, d);
    let mut out = PlaneChecks {
        stats: s.clone(),
        ..PlaneChecks::default()
    };
    if d.is_empty() {
        out.results.push((Verdict::No, Check::Empty));
        return out;
    }
    let pc = &c.plane;
    let mut push = |v: Verdict, k: Check| out.results.push((v, k));
    let mut bad = BTreeSet::new();
    let of = |q: PlanePart| {
        d.cells
            .iter()
            .filter(|(_, p)| **p == q)
            .map(|(k, _)| *k)
            .collect::<Vec<_>>()
    };

    let cockpits = of(PlanePart::Cockpit);
    if cockpits.is_empty() {
        push(Verdict::No, Check::NoCockpit);
    } else {
        push(
            Verdict::Ok,
            Check::Seats {
                count: cockpits.len() as u32,
            },
        );
    }
    use PlanePart::*;
    for &(x, y) in &cockpits {
        for xx in x + 1..pc.cols {
            if let Some(
                p @ (Jet | RotorMast | TiltNacelle | Fin | TailRotor | Tailplane | Wing | CargoPod
                | UtilityPod),
            ) = d.at(xx, y)
            {
                bad.insert((x, y));
                push(Verdict::No, Check::CockpitBlocked { by: p });
                break;
            }
        }
    }
    let loose = d.loose();
    if loose.is_empty() {
        push(Verdict::Ok, Check::Joined);
    } else {
        push(
            Verdict::No,
            Check::Loose {
                count: loose.len() as u32,
            },
        );
        bad.extend(loose);
    }
    if d.cells.values().any(|p| c.plane_spec(*p).power_kw > 0.0) {
        push(Verdict::Ok, Check::Engines { kw: s.power_kw });
    } else {
        push(Verdict::No, Check::NoEngine);
    }
    for (x, y) in of(PropEngine) {
        if (x + 1..pc.cols).any(|xx| d.at(xx, y).is_some()) {
            bad.insert((x, y));
            push(Verdict::No, Check::PropDiscBlocked);
        }
    }
    for (x, y) in of(Jet) {
        if d.at(x - 1, y).is_some() {
            bad.insert((x, y));
            push(Verdict::No, Check::JetExhaustBlocked);
        }
    }
    if s.fuel_kg > 0.0 {
        push(Verdict::Ok, Check::Fuel { kg: s.fuel_kg });
    } else {
        push(Verdict::No, Check::NoFuel);
    }
    if s.gear + s.floats >= 2 {
        if s.floats > 0 {
            push(Verdict::Ok, Check::Floats { count: s.floats });
        } else {
            let skids = d.cells.values().any(|p| *p == RotorMast) && s.wing_m2 == 0.0;
            push(
                Verdict::Ok,
                Check::Wheels {
                    count: s.gear,
                    skids,
                },
            );
        }
    } else {
        push(Verdict::No, Check::NothingToStandOn);
    }
    if s.can_hover {
        push(Verdict::Ok, Check::Hovers { margin: s.hover });
    }
    if s.wing_m2 > 0.0 {
        let limit = pc.runway_stall_m_s;
        if s.can_use_runway {
            push(
                Verdict::Ok,
                Check::Runway {
                    stall_m_s: s.stall_m_s,
                },
            );
        } else if s.can_hover {
            push(
                Verdict::Warn,
                Check::VerticalOnly {
                    stall_m_s: s.stall_m_s,
                    limit_m_s: limit,
                },
            );
        } else {
            push(
                Verdict::No,
                Check::CannotTakeOff {
                    stall_m_s: s.stall_m_s,
                    limit_m_s: limit,
                },
            );
        }
    } else if !s.can_hover {
        if s.thrust_n > 0.0 {
            push(Verdict::No, Check::RotorsTooWeak { margin: s.hover });
        } else {
            push(Verdict::No, Check::CannotFly);
        }
    }
    let masts = of(RotorMast);
    let tails = of(TailRotor);
    if masts.len() == 1 {
        let (mx, my) = masts[0];
        if tails.iter().any(|(tx, _)| mx - tx >= 3) {
            push(Verdict::Ok, Check::TailRotor);
        } else {
            bad.insert((mx, my));
            push(
                Verdict::No,
                if tails.is_empty() {
                    Check::NoTailRotor
                } else {
                    Check::TailRotorTooClose
                },
            );
        }
    } else if masts.len() >= 2 {
        push(
            Verdict::Ok,
            Check::Contrarotating {
                masts: masts.len() as u32,
            },
        );
    }
    let nacelles = of(TiltNacelle);
    if !nacelles.is_empty() {
        let lone: Vec<(i32, i32)> = nacelles
            .iter()
            .copied()
            .filter(|&(x, y)| y == pc.mid || d.at(x, 2 * pc.mid - y) != Some(TiltNacelle))
            .collect();
        if lone.is_empty() {
            push(
                Verdict::Ok,
                Check::NacellePairs {
                    count: nacelles.len() as u32,
                },
            );
        } else {
            bad.extend(lone);
            push(Verdict::No, Check::NacelleUnpaired);
        }
    }
    if s.wing_m2 > 0.0 && s.can_use_runway {
        if let Some(cl) = s.centre_of_lift {
            let gap = s.cg - cl;
            if gap < 0.0 {
                push(Verdict::No, Check::TailHeavy { behind_m: -gap });
            } else if gap > 1.5 {
                push(Verdict::No, Check::NoseHeavy { ahead_m: gap });
            } else {
                push(Verdict::Ok, Check::Balanced { ahead_m: gap });
            }
        }
    }
    if s.can_hover {
        if let Some(axis) = s.rotor_axis {
            let gap = s.cg - axis;
            if gap.abs() <= 0.6 {
                push(Verdict::Ok, Check::HangsLevel { off_m: gap.abs() });
            } else {
                push(
                    Verdict::No,
                    Check::TipsOver {
                        off_m: gap.abs(),
                        ahead: gap > 0.0,
                    },
                );
            }
        }
    }
    let kind = s.kind();
    if s.wing_m2 > 0.0 && kind != Kind::Helicopter {
        let (ail, elev, rud) = surfaces(c, d);
        let short = if kind == Kind::Vtol {
            Verdict::Warn
        } else {
            Verdict::No
        };
        if ail.is_empty() {
            push(short, Check::NoAileron);
        } else {
            push(
                Verdict::Ok,
                Check::Ailerons {
                    count: ail.len() as u32,
                },
            );
        }
        if elev.is_empty() {
            push(short, Check::NoElevator);
        } else {
            push(
                Verdict::Ok,
                Check::Elevators {
                    count: elev.len() as u32,
                },
            );
        }
        if rud.is_empty() {
            push(short, Check::NoRudder);
        } else {
            push(
                Verdict::Ok,
                Check::Rudders {
                    count: rud.len() as u32,
                },
            );
        }
    }
    if s.width_m <= pc.door_m {
        push(
            Verdict::Ok,
            Check::FitsDoor {
                width_m: s.width_m,
                door_m: pc.door_m,
            },
        );
    } else {
        push(
            Verdict::No,
            Check::TooWide {
                width_m: s.width_m,
                door_m: pc.door_m,
            },
        );
    }
    out.bad = bad;
    out
}
