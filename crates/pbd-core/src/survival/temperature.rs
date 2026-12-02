//! Body temperature (`survival-mode` design 13 and 14): how a place feels,
//! from the atmosphere's own sample at the player and what is around them,
//! and the body's slow approach to the temperature that feel sets.
//!
//! The shade test is a short CPU march toward the sun through the terrain
//! ([`shaded`]), never a GPU read (CLAUDE.md, "Architecture and authority").

use glam::DVec3;

use super::config::{BodyConfig, SurvivalConfig};
use crate::atmosphere::Sample;

/// What is worn in the two slots (design 13): good codes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worn {
    pub head: Option<String>,
    pub body: Option<String>,
}

impl Worn {
    fn items(&self) -> impl Iterator<Item = &str> {
        self.head.iter().chain(self.body.iter()).map(String::as_str)
    }
}

/// The `fires` source of a forest fire's burning cell, which, unlike a
/// hearth, heats past comfort.
pub const WILDFIRE: &str = "wildfire";

/// A fire near the player: its `fires` source (`block:campfire`,
/// `held:torch`) and its distance, m (0 for one in hand).
#[derive(Clone, Debug, PartialEq)]
pub struct FireNear {
    pub source: String,
    pub distance_m: f32,
}

/// Everything at the player that sets how the place feels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exposure {
    /// The air at the ground's height, deg C (`Sample::air_c`).
    pub air_c: f32,
    /// Sunlight reaching the ground, W/m^2.
    pub sunlight_wm2: f32,
    /// Relative humidity, 0..1.
    pub humidity: f32,
    /// Surface wind speed, m/s.
    pub wind_mps: f32,
    /// Standing on desert ground: its sun feels hotter
    /// (`desert_sun_c_at_1000_wm2`). The caller's to set from the biome.
    pub desert: bool,
    /// Rain or snow falling on the player.
    pub rain_on: bool,
    /// A solid cell between the player and the sun ([`shaded`]).
    pub shaded: bool,
    /// The head's cell is water.
    pub in_water: bool,
    /// Under a roof with walls (no sky above; the light field's sky term
    /// below a tenth).
    pub sheltered: bool,
    /// Wet ([`Wet`]): from water or rain in the last `wet_s`.
    pub wet: bool,
    pub fires: Vec<FireNear>,
    pub worn: Worn,
}

impl Exposure {
    /// The weather's part from an atmosphere sample at the player; the rest
    /// (shade, water, shelter, fires, worn) is the caller's to set.
    pub fn from_sample(sample: &Sample) -> Self {
        Self {
            air_c: sample.air_c,
            sunlight_wm2: sample.sunlight,
            humidity: sample.humidity,
            wind_mps: sample.wind.length(),
            rain_on: sample.rain_rate > 0.0 || sample.rain_seen > 0.05,
            ..Self::default()
        }
    }
}

/// The warmth of the fires within reach, deg C: each fire's `c` falling in a
/// straight line to 0 at its reach; a fire in hand (reach 0) counts whole.
pub fn fire_warmth(cfg: &BodyConfig, fires: &[FireNear]) -> f32 {
    fires
        .iter()
        .filter_map(|near| {
            let heat = cfg.fires.iter().find(|f| f.source == near.source)?;
            if heat.reach_m <= 0.0 {
                return Some(heat.c);
            }
            let k = 1.0 - near.distance_m.max(0.0) / heat.reach_m;
            (k > 0.0).then_some(heat.c * k)
        })
        .sum()
}

/// Whether any fire listed is within its reach (a wet body dries faster
/// there).
pub fn near_fire(cfg: &BodyConfig, fires: &[FireNear]) -> bool {
    fire_warmth(cfg, fires) > 0.0
}

/// How the place feels, deg C (design 13's table).
pub fn feel(cfg: &BodyConfig, e: &Exposure) -> f32 {
    let f = &cfg.feel;
    let worn: Vec<_> = e
        .worn
        .items()
        .filter_map(|item| cfg.worn.iter().find(|w| w.item == item))
        .collect();
    let mut c = if e.in_water {
        e.air_c.clamp(f.water_c.0, f.water_c.1) + f.in_water_c
    } else {
        let mut c = e.air_c;
        if !e.shaded {
            let sun_mult: f32 = worn.iter().map(|w| w.sun_mult).product();
            let per_1000 = f.sun_c_at_1000_wm2
                + if e.desert {
                    f.desert_sun_c_at_1000_wm2
                } else {
                    0.0
                };
            c += per_1000 * (e.sunlight_wm2.max(0.0) / 1000.0) * sun_mult;
        }
        if e.air_c > f.humid_above_c {
            c += (e.humidity - 0.5).max(0.0) * f.humid_c_per_unit;
        }
        if e.air_c < f.chill_below_c {
            c -= f.chill_c_per_mps * (e.wind_mps - f.chill_above_mps).max(0.0);
        }
        if e.rain_on {
            c += f.rain_c;
        }
        if e.wet {
            c += f.wet_c;
        }
        c
    };
    // A hearth (a campfire, a brazier, a torch) warms toward comfort and no
    // further (Day pass 2: on a 26 C evening by the campfire the feel read
    // 40 C and a thirsty body took heat strain from the fire). A wildfire
    // burns on past it.
    let (wild, hearth): (Vec<FireNear>, Vec<FireNear>) =
        e.fires.iter().cloned().partition(|f| f.source == WILDFIRE);
    c += fire_warmth(cfg, &hearth).min((cfg.comfort_c.1 - c).max(0.0));
    c += fire_warmth(cfg, &wild);
    if e.sheltered {
        c += (f.shelter_c - c) * f.shelter_pull;
    }
    for w in &worn {
        if c < f.shelter_c {
            c += w.cold_c;
        } else if c > cfg.comfort_c.1 {
            c += w.hot_c;
        }
    }
    c
}

/// The temperature the body heads for at `feel_c` (design 13). `dry` is
/// water below `water.dry_below`; `hard` a sprint or a hard swim; `passed_out`
/// holds it at `pass_out.cool_to_c` at most.
pub fn target_c(cfg: &SurvivalConfig, feel_c: f32, dry: bool, hard: bool, passed_out: bool) -> f32 {
    let b = &cfg.body;
    let (lo, hi) = b.comfort_c;
    let mut t = if feel_c > hi {
        b.start_c
            + (feel_c - hi)
                * if dry {
                    b.hot_dry_c_per_c
                } else {
                    b.hot_c_per_c
                }
    } else if feel_c < lo {
        b.start_c - (lo - feel_c) * b.cold_c_per_c
    } else {
        b.start_c
    };
    if hard && feel_c > hi {
        t += b.exertion_c;
    }
    if passed_out {
        t = t.min(cfg.pass_out.cool_to_c);
    }
    t
}

/// The body after `dt` seconds of play heading for `target_c`, with the time
/// constant `body.time_constant_s`: exact for a target held over the step.
pub fn approach(cfg: &BodyConfig, body_c: f32, target_c: f32, dt: f32) -> f32 {
    approach_with(cfg.time_constant_s, body_c, target_c, dt)
}

/// [`approach`] for a body that may be watered: cooling toward a lower
/// target from over `start_c` (heat, not cold) with water at or over
/// `heat_strain.dry_from` uses the shorter
/// `cool_watered_time_constant_s`, so a drink in the heat is felt.
pub fn approach_watered(cfg: &BodyConfig, body_c: f32, target_c: f32, water: f32, dt: f32) -> f32 {
    let tau = if target_c < body_c && body_c > cfg.start_c && water >= cfg.heat_strain.dry_from {
        cfg.cool_watered_time_constant_s
    } else {
        cfg.time_constant_s
    };
    approach_with(tau, body_c, target_c, dt)
}

fn approach_with(tau_s: f32, body_c: f32, target_c: f32, dt: f32) -> f32 {
    target_c + (body_c - target_c) * (-dt / tau_s).exp()
}

/// What sets the strains' rates this tick ("Heat and cold build over time").
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StrainInput {
    pub feel_c: f32,
    /// Water, pts.
    pub water: f32,
    pub wet: bool,
    pub hungry: bool,
    pub still: bool,
    /// Sprinting or swimming hard.
    pub hard: bool,
    /// Within a fire's reach or under a shelter.
    pub warmed: bool,
}

/// Heat and cold strain, deg C, after `dt` seconds of play.
pub fn step_strains(
    cfg: &BodyConfig,
    heat_c: f32,
    cold_c: f32,
    i: &StrainInput,
    dt: f32,
) -> (f32, f32) {
    let hours = dt / (crate::daylight::DAY_S / 24.0);
    let h = &cfg.heat_strain;
    let dryness = (1.0 - i.water / h.dry_from.max(1e-3)).clamp(0.0, 1.0);
    let hotness = ((i.feel_c - h.warm_from_c) / h.span_c).clamp(0.0, h.max_hotness);
    let heat = if dryness > 0.0 && hotness > 0.0 {
        let ex = if i.hard { 1.0 + h.exertion_mult } else { 1.0 };
        heat_c + h.rise_c_per_h * dryness * hotness * ex * hours
    } else {
        let r = if dryness > 0.0 {
            h.recover_c_per_h
        } else {
            h.recover_watered_c_per_h
        };
        heat_c - r * hours
    };
    let c = &cfg.cold_strain;
    let coldness = ((c.cold_from_c - i.feel_c) / c.span_c).clamp(0.0, c.max_coldness);
    let cold = if coldness > 0.0 && !i.warmed {
        let mut mult = 1.0;
        if i.wet {
            mult += c.wet_add;
        }
        if i.hungry {
            mult += c.hungry_add;
        }
        if i.still {
            mult += c.still_add;
        }
        if i.hard {
            mult -= c.exertion_sub;
        }
        cold_c + c.fall_c_per_h * coldness * mult.max(c.min_mult) * hours
    } else {
        cold_c - c.recover_c_per_h * hours
    };
    (heat.clamp(0.0, h.max_c), cold.clamp(0.0, c.max_c))
}

/// The body's state (design 14's table).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyState {
    Fine,
    /// Water used faster.
    Hot,
    /// Health drains; the screen's edge warms; the HUD's heat stroke warning.
    Exhaustion,
    /// At or past `stroke_c`: the blow and the pass-out.
    Stroke,
    Cool,
    /// Stamina refills at half rate; food burns faster (shivering).
    Cold,
    /// As cold, and health drains.
    Hypothermia,
}

impl BodyState {
    pub fn of(cfg: &BodyConfig, body_c: f32) -> Self {
        if body_c >= cfg.stroke_c {
            BodyState::Stroke
        } else if body_c >= cfg.exhaustion_c {
            BodyState::Exhaustion
        } else if body_c >= cfg.hot_c {
            BodyState::Hot
        } else if body_c < cfg.hypothermia_c {
            BodyState::Hypothermia
        } else if body_c < cfg.cold_c {
            BodyState::Cold
        } else if body_c < cfg.cool_c {
            BodyState::Cool
        } else {
            BodyState::Fine
        }
    }

    /// Shivering: cold or worse.
    pub fn shivering(self) -> bool {
        matches!(self, BodyState::Cold | BodyState::Hypothermia)
    }

    /// The heat stroke warning above the hotbar (design 9, G8).
    pub fn heat_warning(self) -> bool {
        matches!(self, BodyState::Exhaustion | BodyState::Stroke)
    }

    /// The thermometer shows outside fine (design 9).
    pub fn shown(self) -> bool {
        !matches!(self, BodyState::Fine | BodyState::Cool)
    }
}

/// Being wet (design 13): for `wet_s` after leaving water or rain, drying
/// faster within a fire's reach.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wet {
    pub left_s: f32,
}

impl Wet {
    /// `dt` of play: soaked again while in water or rain, drying otherwise.
    pub fn step(&mut self, cfg: &BodyConfig, soaking: bool, by_fire: bool, dt: f32) {
        if soaking {
            self.left_s = cfg.feel.wet_s;
        } else {
            let rate = if by_fire {
                cfg.feel.wet_fire_dry_mult
            } else {
                1.0
            };
            self.left_s = (self.left_s - dt * rate).max(0.0);
        }
    }

    pub fn is_wet(self) -> bool {
        self.left_s > 0.0
    }
}

/// The shade test (design 13): whether a solid cell stands between the
/// point `from` and the sun within `shade_march_layers` layers of height.
/// `from`, `sun` and `up` are in one frame (the body's, in f64: a query,
/// never a stored state); `sun` points toward the sun. `solid` answers for a
/// point, from the column tier. A sun at or below the horizon is shade.
pub fn shaded(
    cfg: &BodyConfig,
    from: DVec3,
    sun: DVec3,
    up: DVec3,
    mut solid: impl FnMut(DVec3) -> bool,
) -> bool {
    let sun = sun.normalize_or_zero();
    let rise = sun.dot(up);
    if rise <= 0.0 {
        return true;
    }
    let f = &cfg.feel;
    let top = f64::from(f.shade_march_layers);
    let step = f64::from(f.shade_step_m);
    let max = f64::from(f.shade_max_m);
    let mut along = step;
    while along <= max && along * rise <= top {
        if solid(from + sun * along) {
            return true;
        }
        along += step;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desert() -> Exposure {
        Exposure {
            air_c: 38.0,
            sunlight_wm2: 900.0,
            humidity: 0.15,
            wind_mps: 2.0,
            ..Exposure::default()
        }
    }

    fn tundra() -> Exposure {
        Exposure {
            air_c: -18.0,
            wind_mps: 6.0,
            humidity: 0.6,
            ..Exposure::default()
        }
    }

    /// Where the body settles: the target, as `approach` reaches it.
    fn settles(cfg: &SurvivalConfig, e: &Exposure, dry: bool) -> f32 {
        target_c(cfg, feel(&cfg.body, e), dry, false, false)
    }

    /// A drink is felt (overnight pass 2): a watered body over its target
    /// cools on the shorter time constant, about 1.5 C of a 2 C excess in
    /// three minutes; a dry one keeps the slow one, and warming is unchanged.
    #[test]
    fn a_watered_body_cools_faster_than_a_dry_one() {
        let cfg = SurvivalConfig::shipped();
        let b = &cfg.body;
        let watered = approach_watered(b, 39.0, 37.0, 80.0, 180.0);
        let dry = approach_watered(b, 39.0, 37.0, 5.0, 180.0);
        assert!((dry - approach(b, 39.0, 37.0, 180.0)).abs() < 1e-5);
        assert!(watered < 37.5, "{watered}");
        assert!(dry > 37.9, "{dry}");
        let warming = approach_watered(b, 35.0, 37.0, 80.0, 180.0);
        assert!((warming - approach(b, 35.0, 37.0, 180.0)).abs() < 1e-5);
    }

    #[test]
    fn the_desert_noon_example() {
        let cfg = SurvivalConfig::shipped();
        assert!((feel(&cfg.body, &desert()) - 43.4).abs() < 0.01);
        // Watered: hot, never a stroke.
        assert!((settles(&cfg, &desert(), false) - 39.1).abs() < 0.05);
        // Out of water it heads for 40.5 and reaches 40.0 in about 7.8 min.
        let dry = settles(&cfg, &desert(), true);
        assert!((dry - 40.5).abs() < 0.05);
        let (mut body, mut t) = (37.0, 0.0);
        while body < 40.0 {
            body = approach(&cfg.body, body, dry, 1.0);
            t += 1.0;
        }
        assert!((t / 60.0 - 7.8_f32).abs() < 0.2, "{t} s");
    }

    #[test]
    fn shade_is_cooler_than_sun() {
        let cfg = SurvivalConfig::shipped();
        let shade = Exposure {
            shaded: true,
            ..desert()
        };
        let in_shade = settles(&cfg, &shade, false);
        assert!((in_shade - 38.4).abs() < 0.05, "{in_shade}");
        assert!(in_shade < settles(&cfg, &desert(), false));
        // A straw hat halves the sun.
        let hat = Exposure {
            worn: Worn {
                head: Some("straw-hat".into()),
                body: None,
            },
            ..desert()
        };
        let f = feel(&cfg.body, &hat);
        assert!((f - 40.7).abs() < 0.01, "{f}");
    }

    #[test]
    fn the_tundra_night_example_a_cloak_and_a_fire_each_warmer() {
        let cfg = SurvivalConfig::shipped();
        let bare = tundra();
        assert!((feel(&cfg.body, &bare) - -20.0).abs() < 0.01);
        let cloak = Exposure {
            worn: Worn {
                head: None,
                body: Some("wool-cloak".into()),
            },
            ..tundra()
        };
        let fire = Exposure {
            fires: vec![FireNear {
                source: "block:campfire".into(),
                distance_m: 2.0,
            }],
            ..cloak.clone()
        };
        let (a, b, c) = (
            settles(&cfg, &bare, false),
            settles(&cfg, &cloak, false),
            settles(&cfg, &fire, false),
        );
        // The fire 2 m off: 36.1 C at a 5 m reach, warmer at 8 m (2026-12-01).
        assert!(
            (a - 34.0).abs() < 0.05 && (b - 35.0).abs() < 0.05,
            "{a} {b}"
        );
        assert!(c > 36.1 && c < 37.0, "{c}");
        assert!(a < b && b < c);
        assert_eq!(BodyState::of(&cfg.body, a), BodyState::Hypothermia);
        assert_eq!(BodyState::of(&cfg.body, b), BodyState::Cold);
        assert_eq!(BodyState::of(&cfg.body, c), BodyState::Fine);
    }

    #[test]
    fn a_campfire_warms_to_comfort_but_a_wildfire_burns_past_it() {
        let cfg = SurvivalConfig::shipped();
        let top = cfg.body.comfort_c.1;
        // A warm evening (Day pass 2): 26 C air, no sun, 2 m from the fire.
        let evening = Exposure {
            air_c: 24.0,
            humidity: 0.3,
            ..Default::default()
        };
        let near = |source: &str| Exposure {
            fires: vec![FireNear {
                source: source.into(),
                distance_m: 2.0,
            }],
            ..evening.clone()
        };
        let bare = feel(&cfg.body, &evening);
        let camp = feel(&cfg.body, &near("block:campfire"));
        assert!((camp - top).abs() < 0.01, "{bare} -> {camp}");
        // Already past comfort: the hearth adds nothing.
        let hot = Exposure {
            air_c: 30.0,
            ..near("block:campfire")
        };
        assert!((feel(&cfg.body, &hot) - 30.0).abs() < 0.01);
        // A forest fire still heats past it.
        assert!(feel(&cfg.body, &near(WILDFIRE)) > top + 5.0);
    }

    #[test]
    fn water_and_wet_and_rain_cool() {
        let cfg = SurvivalConfig::shipped();
        let swim = Exposure {
            in_water: true,
            ..desert()
        };
        assert_eq!(feel(&cfg.body, &swim), 24.0);
        let mut wet = Wet::default();
        wet.step(&cfg.body, true, false, 1.0);
        assert!(wet.is_wet());
        wet.step(&cfg.body, false, true, 60.0);
        assert!(!wet.is_wet());
        let rain = Exposure {
            rain_on: true,
            ..tundra()
        };
        assert!(feel(&cfg.body, &rain) < feel(&cfg.body, &tundra()));
    }

    #[test]
    fn the_shade_march_finds_a_rock_toward_the_sun() {
        let cfg = SurvivalConfig::shipped();
        let up = DVec3::Y;
        let sun = DVec3::new(1.0, 1.0, 0.0);
        // A rock overhang 3 m up and 3 m sunward.
        let rock = |p: DVec3| (2.5..3.5).contains(&p.x) && (2.5..3.5).contains(&p.y);
        assert!(shaded(&cfg.body, DVec3::ZERO, sun, up, rock));
        assert!(!shaded(&cfg.body, DVec3::ZERO, sun, up, |_| false));
        // Past 8 layers up nothing counts.
        let high = |p: DVec3| p.y > 9.0;
        assert!(!shaded(&cfg.body, DVec3::ZERO, sun, up, high));
        // Night is shade.
        assert!(shaded(&cfg.body, DVec3::ZERO, -sun, up, |_| false));
    }
}
