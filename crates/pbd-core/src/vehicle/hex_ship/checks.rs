//! The builder's checks (`vehicle-yards` design 3, the M23 page's `checks`):
//! each is a typed result carrying its numbers. The builder's panel turns
//! them into words from the locale file; nothing here is text.

use super::hydro::Hydro;
use super::walk::{Walk, walk};
use super::{Block, ShipCell, ShipConfig, ShipDesign};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Ok,
    /// Allowed, with a note.
    Warn,
    /// Refused: the design does not float out.
    No,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    Empty,
    NoHelm,
    HelmAft,
    HelmNotOnDeck,
    HelmNotAft,
    NoRudder,
    RudderNotHung,
    RudderWet,
    RudderDry,
    /// A mast at this layer stands on something other than the keel.
    MastNotStepped {
        layer: i32,
        under: Option<Block>,
    },
    MastsStepped {
        count: u32,
    },
    Sinks {
        mass_t: f64,
    },
    Freeboard {
        m: f64,
    },
    FreeboardLow {
        m: f64,
    },
    Stiff {
        gm: f64,
    },
    Tender {
        gm: f64,
    },
    Capsizes {
        gm: f64,
    },
    Loose {
        count: u32,
    },
    Joined,
    Beam {
        rows: i32,
        m: f64,
    },
    TooNarrow,
    SailsUnhung {
        count: u32,
    },
    Cramped {
        count: u32,
    },
    Headroom,
    NoGangway,
    WalkToHelm {
        places: u32,
    },
    HelmUnreachable,
    BoilerHalf,
    ReactorHalf,
    NoCoal,
    NoOil,
    NoBattery,
    NoTurbine,
    NoPropeller,
    Funnel,
    NoFunnel,
    ReactorBare {
        count: u32,
    },
    ReactorShielded,
    PropellerDry,
    PropellerNotAft,
    PropellerNoShaft,
    Propellers {
        count: u32,
    },
    /// Shaft power, top speed and hours at full power (`None`: no limit).
    Shaft {
        kw: f64,
        top_speed: f64,
        hours: Option<f64>,
    },
    OarBenches {
        count: u32,
        kw: f64,
    },
    FitsDock,
    TooBigForDock,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checks {
    pub results: Vec<(Verdict, Check)>,
    /// Cells a failing check points at, drawn red in the builder.
    pub bad: BTreeSet<ShipCell>,
    pub walk: Walk,
}

impl Checks {
    /// Every check passes or only warns: the design may be floated out.
    pub fn passes(&self) -> bool {
        !self.results.iter().any(|(v, _)| *v == Verdict::No)
    }

    pub fn has(&self, check: &Check) -> bool {
        self.results.iter().any(|(_, c)| c == check)
    }

    pub fn failing(&self) -> impl Iterator<Item = &Check> {
        self.results
            .iter()
            .filter(|(v, _)| *v == Verdict::No)
            .map(|(_, c)| c)
    }
}

pub fn check(config: &ShipConfig, design: &ShipDesign, s: &Hydro) -> Checks {
    let mut out = Checks::default();
    if design.is_empty() {
        out.results.push((Verdict::No, Check::Empty));
        return out;
    }
    let w = walk(config, design);
    let kind = |c: ShipCell| design.at(c).map(|b| config.kind(b));
    let solid = |c: ShipCell| kind(c).is_some_and(|k| k.solid());
    let enclosed = |c: ShipCell| kind(c).is_some_and(|k| k.enclosed());
    let of = |b: Block| -> Vec<ShipCell> {
        design
            .cells
            .iter()
            .filter(|(_, x)| **x == b)
            .map(|(c, _)| *c)
            .collect()
    };
    let (mut xmin, mut xmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for &c in design.cells.keys().filter(|&&c| solid(c)) {
        xmin = xmin.min(c.x());
        xmax = xmax.max(c.x());
    }
    let aft = |c: ShipCell| c.x() <= xmin + (xmax - xmin) / 3.0 + 0.01;
    let push = |out: &mut Checks, v: Verdict, c: Check| out.results.push((v, c));

    // The helm.
    let helms = of(Block::Helm);
    if helms.is_empty() {
        push(&mut out, Verdict::No, Check::NoHelm);
    }
    for &h in &helms {
        let on_deck = solid(h.up(-1));
        if aft(h) && on_deck {
            push(&mut out, Verdict::Ok, Check::HelmAft);
        } else {
            out.bad.insert(h);
            let c = if aft(h) {
                Check::HelmNotOnDeck
            } else {
                Check::HelmNotAft
            };
            push(&mut out, Verdict::No, c);
        }
    }

    // The rudder, hung on the sternpost below the waterline.
    let rudders = of(Block::Rudder);
    let hung: Vec<ShipCell> = rudders
        .iter()
        .copied()
        .filter(|&r| solid(r.forward()) && r.x() < xmin)
        .collect();
    for &r in rudders.iter().filter(|r| !hung.contains(r)) {
        out.bad.insert(r);
    }
    if rudders.is_empty() {
        push(&mut out, Verdict::No, Check::NoRudder);
    } else if hung.len() < rudders.len() {
        push(&mut out, Verdict::No, Check::RudderNotHung);
    } else if rudders.iter().any(|r| (r.layer as f64) < s.waterline) {
        push(&mut out, Verdict::Ok, Check::RudderWet);
    } else {
        push(&mut out, Verdict::No, Check::RudderDry);
    }

    // Masts stepped on the keel.
    let mut masts = 0;
    let mut unstepped = false;
    for m in of(Block::Mast) {
        let under = design.at(m.up(-1));
        if under == Some(Block::Mast) {
            continue;
        }
        masts += 1;
        if under != Some(Block::Keel) {
            unstepped = true;
            out.bad.insert(m);
            push(
                &mut out,
                Verdict::No,
                Check::MastNotStepped {
                    layer: m.layer,
                    under,
                },
            );
        }
    }
    if masts > 0 && !unstepped {
        push(&mut out, Verdict::Ok, Check::MastsStepped { count: masts });
    }

    // Floating, freeboard and stability.
    if s.sinks {
        push(&mut out, Verdict::No, Check::Sinks { mass_t: s.mass_t });
    } else {
        if s.freeboard_m >= 1.0 {
            push(&mut out, Verdict::Ok, Check::Freeboard { m: s.freeboard_m });
        } else {
            push(
                &mut out,
                Verdict::No,
                Check::FreeboardLow { m: s.freeboard_m },
            );
        }
        let gm = s.gm;
        if gm > 0.5 {
            push(&mut out, Verdict::Ok, Check::Stiff { gm });
        } else if gm > 0.0 {
            push(&mut out, Verdict::Ok, Check::Tender { gm });
        } else {
            push(&mut out, Verdict::No, Check::Capsizes { gm });
        }
    }

    // Every cell joined to the rest.
    let first = *design.cells.keys().next().expect("not empty");
    let mut seen = BTreeSet::from([first]);
    let mut stack = vec![first];
    while let Some(c) = stack.pop() {
        let mut around = c.around().to_vec();
        around.extend([c.up(1), c.up(-1)]);
        for n in around {
            if design.at(n).is_some() && seen.insert(n) {
                stack.push(n);
            }
        }
    }
    let loose: Vec<ShipCell> = design
        .cells
        .keys()
        .copied()
        .filter(|c| !seen.contains(c))
        .collect();
    if loose.is_empty() {
        push(&mut out, Verdict::Ok, Check::Joined);
    } else {
        let count = loose.len() as u32;
        out.bad.extend(loose);
        push(&mut out, Verdict::No, Check::Loose { count });
    }

    // The beam: two cells at least, for the seven buoyancy sub-cells.
    if s.rows >= 2 {
        push(
            &mut out,
            Verdict::Ok,
            Check::Beam {
                rows: s.rows,
                m: s.beam_m,
            },
        );
    } else {
        push(&mut out, Verdict::No, Check::TooNarrow);
    }

    // Sails joined to a mast above the main deck.
    let unhung: Vec<ShipCell> = of(Block::Sail)
        .into_iter()
        .filter(|c| !s.hung_sails.contains(c))
        .collect();
    if !unhung.is_empty() {
        let count = unhung.len() as u32;
        out.bad.extend(unhung);
        push(&mut out, Verdict::No, Check::SailsUnhung { count });
    }

    // Headroom and the walk from the gangway to the helm.
    if w.cramped.is_empty() {
        push(&mut out, Verdict::Ok, Check::Headroom);
    } else {
        let count = w.cramped.len() as u32;
        push(&mut out, Verdict::Warn, Check::Cramped { count });
    }
    if w.start.is_none() {
        push(&mut out, Verdict::No, Check::NoGangway);
    } else if w.ok {
        let places = w.reach.len() as u32;
        push(&mut out, Verdict::Ok, Check::WalkToHelm { places });
    } else {
        push(&mut out, Verdict::No, Check::HelmUnreachable);
    }

    // Power (`steer-and-sail` decision 4).
    let n = s.machinery;
    if n.any_engine_part() {
        if n.boilers % 2 == 1 {
            push(&mut out, Verdict::No, Check::BoilerHalf);
        } else if n.reactors % 2 == 1 {
            push(&mut out, Verdict::No, Check::ReactorHalf);
        }
        if n.boilers > 0 && n.coal_bunkers == 0 {
            push(&mut out, Verdict::No, Check::NoCoal);
        }
        if n.diesels > 0 && n.oil_tanks == 0 {
            push(&mut out, Verdict::No, Check::NoOil);
        }
        if n.motors > 0 && n.batteries == 0 {
            push(&mut out, Verdict::No, Check::NoBattery);
        }
        if (n.boilers > 0 || n.reactors > 0) && n.turbines == 0 {
            push(&mut out, Verdict::No, Check::NoTurbine);
        }
        if n.engines() > 0 && n.propellers == 0 {
            push(&mut out, Verdict::No, Check::NoPropeller);
        }
        let boilers = of(Block::Boiler);
        if !boilers.is_empty() {
            // A funnel straight up from a boiler stack to the open air.
            let vented = boilers.iter().any(|&b| {
                let mut c = b.up(1);
                while design.at(c) == Some(Block::Boiler) {
                    c = c.up(1);
                }
                if design.at(c) != Some(Block::Funnel) {
                    return false;
                }
                while design.at(c) == Some(Block::Funnel) {
                    c = c.up(1);
                }
                design.at(c).is_none()
            });
            if vented {
                push(&mut out, Verdict::Ok, Check::Funnel);
            } else {
                out.bad.extend(boilers);
                push(&mut out, Verdict::No, Check::NoFunnel);
            }
        }
        let core = of(Block::Reactor);
        if !core.is_empty() {
            let shielded =
                |c: ShipCell| matches!(design.at(c), Some(Block::Reactor | Block::Shielding));
            let bare: Vec<ShipCell> = core
                .iter()
                .copied()
                .filter(|&c| !(c.around().into_iter().all(shielded) && shielded(c.up(1))))
                .collect();
            if bare.is_empty() {
                push(&mut out, Verdict::Ok, Check::ReactorShielded);
            } else {
                let count = bare.len() as u32;
                out.bad.extend(bare);
                push(&mut out, Verdict::No, Check::ReactorBare { count });
            }
        }
        let props = of(Block::Propeller);
        let mut prop_failed = false;
        for &p in &props {
            let shaft = solid(p.forward()) || enclosed(p.forward());
            let wet = (p.layer as f64) < s.waterline;
            if !(shaft && aft(p) && wet) {
                out.bad.insert(p);
                prop_failed = true;
                let c = if !wet {
                    Check::PropellerDry
                } else if !aft(p) {
                    Check::PropellerNotAft
                } else {
                    Check::PropellerNoShaft
                };
                push(&mut out, Verdict::No, c);
            }
        }
        if !props.is_empty() && !prop_failed {
            push(
                &mut out,
                Verdict::Ok,
                Check::Propellers {
                    count: props.len() as u32,
                },
            );
        }
        if s.shaft_kw > 0.0 {
            push(
                &mut out,
                Verdict::Ok,
                Check::Shaft {
                    kw: s.shaft_kw,
                    top_speed: s.top_speed,
                    hours: s.endurance_h.is_finite().then_some(s.endurance_h),
                },
            );
        }
    }
    if n.oar_benches > 0 {
        push(
            &mut out,
            Verdict::Ok,
            Check::OarBenches {
                count: n.oar_benches,
                kw: s.row_kw,
            },
        );
    }

    // The dock caps the ship.
    let dock = config.dock;
    let fits = s.length_m <= dock.cells as f64 * super::CELL_W + 0.01
        && s.rows <= dock.rows as i32
        && !s.sinks
        && s.waterline <= dock.draft_layers as f64;
    if fits {
        push(&mut out, Verdict::Ok, Check::FitsDock);
    } else {
        push(&mut out, Verdict::Warn, Check::TooBigForDock);
    }
    out.walk = w;
    out
}
