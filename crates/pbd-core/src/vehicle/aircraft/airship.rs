//! An airship's numbers and checks, as the M24 page's `airshipStats` and
//! `airshipChecks` work them out: the envelope's sections and volume, the
//! gas's lift against the weight, the height it floats to, seats, power,
//! top speed and size; then the checks.

use super::{AircraftConfig, AirshipDesign, AirshipPart, Gas, Verdict};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AirshipStats {
    pub cells: usize,
    /// The envelope's volume, m^3, and the gas in it at the ground.
    pub envelope_m3: f64,
    pub gas_m3: f64,
    pub gas_kg: f64,
    /// What the gas lifts, kg (the game's g scales lift and weight alike).
    pub lift_kg: f64,
    pub water_kg: f64,
    pub empty_kg: f64,
    pub mass_kg: f64,
    /// Lift over mass, kg.
    pub free_kg: f64,
    /// Where the gas fills the envelope, m.
    pub ceiling_m: f64,
    /// The height it floats up to, m; 0 when it cannot float.
    pub floats_m: f64,
    pub gondolas: u32,
    pub seats: u32,
    pub power_kw: f64,
    /// The widest section, m.
    pub widest_m: f64,
    pub top_m_s: f64,
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub rudders: u32,
    pub elevators: u32,
}

/// One section of the envelope: its width, m.
fn sections(c: &AircraftConfig, d: &AirshipDesign) -> Vec<f64> {
    let mut cols: BTreeMap<i32, (i32, i32)> = BTreeMap::new();
    for (&(x, y), &p) in &d.cells {
        if c.airship_spec(p).envelope {
            let e = cols.entry(x).or_insert((i32::MAX, i32::MIN));
            e.0 = e.0.min(y);
            e.1 = e.1.max(y);
        }
    }
    let n = cols.len();
    cols.values()
        .enumerate()
        .map(|(i, (lo, hi))| {
            let end = if i == 0 || i + 1 == n {
                0.62
            } else if i == 1 || i + 2 == n {
                0.88
            } else {
                1.0
            };
            f64::from(hi - lo + 1) * c.airship.cell_m * end
        })
        .collect()
}

pub fn stats(c: &AircraftConfig, d: &AirshipDesign, gas: Gas) -> AirshipStats {
    let mut s = AirshipStats {
        cells: d.cells.len(),
        ..AirshipStats::default()
    };
    if d.is_empty() {
        return s;
    }
    let a = &c.airship;
    let rho_gas = match gas {
        Gas::Helium => a.helium_kg_m3,
        Gas::Hydrogen => a.hydrogen_kg_m3,
    };
    let widths = sections(c, d);
    s.envelope_m3 = widths
        .iter()
        .map(|w| std::f64::consts::FRAC_PI_4 * w * w * a.cell_m)
        .sum();
    s.gas_m3 = a.gas_fill * s.envelope_m3;
    s.gas_kg = rho_gas * s.gas_m3;
    s.lift_kg = (a.air_kg_m3 - rho_gas) * s.gas_m3;
    let spec = |p: AirshipPart| c.airship_spec(p);
    s.water_kg = d.cells.values().map(|p| spec(*p).water_kg).sum();
    s.empty_kg = d.cells.values().map(|p| spec(*p).kg).sum();
    s.mass_kg = s.empty_kg + s.water_kg;
    s.free_kg = s.lift_kg - s.mass_kg;
    s.ceiling_m = -a.scale_height_m * a.gas_fill.ln();
    s.floats_m = if s.free_kg > 0.0 {
        s.ceiling_m + a.scale_height_m * (s.lift_kg / s.mass_kg).ln()
    } else {
        0.0
    };
    s.gondolas = d
        .cells
        .values()
        .filter(|p| **p == AirshipPart::Gondola)
        .count() as u32;
    s.seats = if s.gondolas > 0 {
        1 + 3 * (s.gondolas - 1)
    } else {
        0
    };
    s.power_kw = d.cells.values().map(|p| spec(*p).power_kw).sum();
    s.widest_m = widths.iter().copied().fold(0.0, f64::max);
    let area = std::f64::consts::FRAC_PI_4 * s.widest_m * s.widest_m;
    s.top_m_s = if s.power_kw > 0.0 {
        (2.0 * s.power_kw * 1000.0 * 0.7 / (a.air_kg_m3 * 0.1 * area)).cbrt()
    } else {
        0.0
    };
    let xs = d.cells.keys().map(|k| k.0);
    let ys = d.cells.keys().map(|k| k.1);
    let (x0, x1) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(0));
    let (y0, y1) = (ys.clone().min().unwrap_or(0), ys.max().unwrap_or(0));
    s.length_m = f64::from(x1 - x0 + 1) * a.cell_m;
    s.width_m = f64::from(y1 - y0 + 1) * a.cell_m;
    s.height_m = s.widest_m + 1.6;
    let fins = d
        .cells
        .iter()
        .filter(|(_, p)| **p == AirshipPart::AirshipFin);
    s.rudders = fins.clone().filter(|((_, y), _)| *y == a.mid).count() as u32;
    s.elevators = fins.filter(|((_, y), _)| *y != a.mid).count() as u32;
    s
}

/// One check's outcome, carrying its numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    Empty,
    Joined,
    Loose {
        count: u32,
    },
    Gondola {
        seats: u32,
    },
    NoGondola,
    GondolaUnhung,
    Engines {
        kw: f64,
    },
    NoEngine,
    Rudder,
    NoRudder,
    Elevator,
    NoElevator,
    Floats {
        free_kg: f64,
        water_kg: f64,
        up_to_m: f64,
    },
    TooHeavy {
        over_kg: f64,
    },
    Mooring,
    NoMooring,
    FitsShed {
        width_m: f64,
        height_m: f64,
        door_w_m: f64,
        door_h_m: f64,
    },
    TooBig {
        width_m: f64,
        height_m: f64,
        door_w_m: f64,
        door_h_m: f64,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AirshipChecks {
    pub results: Vec<(Verdict, Check)>,
    pub bad: BTreeSet<(i32, i32)>,
    pub stats: AirshipStats,
}

impl AirshipChecks {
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

pub fn check(c: &AircraftConfig, d: &AirshipDesign, gas: Gas) -> AirshipChecks {
    let s = stats(c, d, gas);
    let mut out = AirshipChecks {
        stats: s.clone(),
        ..AirshipChecks::default()
    };
    if d.is_empty() {
        out.results.push((Verdict::No, Check::Empty));
        return out;
    }
    let a = &c.airship;
    let mut results = Vec::new();
    let mut bad = BTreeSet::new();
    let loose = d.loose();
    if loose.is_empty() {
        results.push((Verdict::Ok, Check::Joined));
    } else {
        results.push((
            Verdict::No,
            Check::Loose {
                count: loose.len() as u32,
            },
        ));
        bad.extend(loose);
    }
    let gas_cols: BTreeSet<i32> = d
        .cells
        .iter()
        .filter(|(_, p)| **p == AirshipPart::GasCell)
        .map(|((x, _), _)| *x)
        .collect();
    let gondolas: Vec<(i32, i32)> = d
        .cells
        .iter()
        .filter(|(_, p)| **p == AirshipPart::Gondola)
        .map(|(k, _)| *k)
        .collect();
    let hung: Vec<(i32, i32)> = gondolas
        .iter()
        .copied()
        .filter(|(x, _)| !gas_cols.contains(x))
        .collect();
    if gondolas.is_empty() {
        results.push((Verdict::No, Check::NoGondola));
    } else if !hung.is_empty() {
        bad.extend(hung);
        results.push((Verdict::No, Check::GondolaUnhung));
    } else {
        results.push((Verdict::Ok, Check::Gondola { seats: s.seats }));
    }
    results.push(if s.power_kw > 0.0 {
        (Verdict::Ok, Check::Engines { kw: s.power_kw })
    } else {
        (Verdict::No, Check::NoEngine)
    });
    results.push(if s.rudders > 0 {
        (Verdict::Ok, Check::Rudder)
    } else {
        (Verdict::No, Check::NoRudder)
    });
    results.push(if s.elevators > 0 {
        (Verdict::Ok, Check::Elevator)
    } else {
        (Verdict::No, Check::NoElevator)
    });
    results.push(if s.free_kg > 0.0 {
        (
            Verdict::Ok,
            Check::Floats {
                free_kg: s.free_kg,
                water_kg: s.water_kg,
                up_to_m: s.floats_m,
            },
        )
    } else {
        (
            Verdict::No,
            Check::TooHeavy {
                over_kg: -s.free_kg,
            },
        )
    });
    let nose = d.cells.keys().map(|k| k.0).max().unwrap_or(0);
    let moored = d
        .cells
        .iter()
        .find(|(_, p)| **p == AirshipPart::MooringCone)
        .is_some_and(|((x, y), _)| *x == nose && *y == a.mid);
    results.push(if moored {
        (Verdict::Ok, Check::Mooring)
    } else {
        (Verdict::Warn, Check::NoMooring)
    });
    let (door_w_m, door_h_m) = (a.door_width_m, a.door_height_m);
    let fits = s.width_m <= door_w_m && s.height_m <= door_h_m;
    let size = (s.width_m, s.height_m);
    results.push(if fits {
        (
            Verdict::Ok,
            Check::FitsShed {
                width_m: size.0,
                height_m: size.1,
                door_w_m,
                door_h_m,
            },
        )
    } else {
        (
            Verdict::No,
            Check::TooBig {
                width_m: size.0,
                height_m: size.1,
                door_w_m,
                door_h_m,
            },
        )
    });
    out.results = results;
    out.bad = bad;
    out
}
