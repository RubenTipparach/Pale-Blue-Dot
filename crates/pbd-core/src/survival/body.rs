//! A player's survival state and its tick (`survival-mode` design 10): the
//! bars of [`super::health`], [`super::hunger`], [`super::water`],
//! [`super::stamina`], [`super::breath`] and [`super::temperature`] put
//! together, as pure functions of the state, the seconds of play stepped and
//! what happened. The in-process server ticks it for each player in a
//! Survival world; a client may tick a copy to predict, and the server's
//! numbers win.
//!
//! The only clock is the `dt` of play handed to [`Vitals::tick`]: nothing
//! here reads a wall clock, so a closed game changes nothing.

use serde::{Deserialize, Serialize};

use super::breath::{Air, Breath, head_air};
use super::config::SurvivalConfig;
use super::health::{Cause, empty_bar_drain, regen_pts_per_s};
use super::hunger::{eaten_water, fills, idle_burn_fp_per_s};
use super::mode::WorldMode;
use super::passout::{Consciousness, Control, Wake};
use super::stamina::{Burst, Effort, Limits, Stamina};
use super::temperature::{self, BodyState, Exposure, Wet};
use super::water::{Note, Sip, drain_per_s, thirst_note};

/// A player's survival state, as the player record keeps it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Vitals {
    /// Health, pts.
    pub health: f32,
    /// Food, fp. f64, as water is: a tick takes a few ten-thousandths of
    /// a point from a bar near 100, which an f32 would round by a percent.
    pub food_fp: f64,
    /// Water, pts.
    pub water: f64,
    pub stamina: Stamina,
    pub breath: Breath,
    /// Body temperature, deg C.
    pub body_c: f32,
    /// Seconds of being wet left.
    pub wet_s: f32,
    pub consciousness: Consciousness,
    /// Heat built up while dry in the heat, deg C (saves before it: 0).
    #[serde(default)]
    pub heat_strain_c: f32,
    /// Cold built up out in the cold, deg C (saves before it: 0).
    #[serde(default)]
    pub cold_strain_c: f32,
}

/// What is going on at the player this tick: the walker's and the world's
/// part, read where the game already knows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conditions {
    pub effort: Effort,
    /// The weather and surroundings at the player ([`Exposure`]); its `wet`
    /// is set from the state's own wet timer.
    pub exposure: Exposure,
    /// The head's cell is water.
    pub head_in_water: bool,
    /// The body is in water deep enough to swim in.
    pub in_deep_water: bool,
    /// The air is below a breathable density (and not in a cabin).
    pub thin_air: bool,
    /// Inside a sealed craft cabin.
    pub in_cabin: bool,
    /// Standing still (cold builds faster).
    pub still: bool,
    /// Asleep in a bedroll: the resting rate (`SurvivalConfig::sleep`).
    pub asleep: bool,
}

/// Something the tick, a hit or a meal raised, for the game to show or act
/// on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The stamina bar ran out.
    Winded,
    /// Back to a quarter.
    Recovered,
    /// A heat stroke: its blow is in the tick's damage.
    PassedOut,
    Woke(Wake),
    /// Health reached 0. The game drops the pack (design 8) and calls
    /// [`Vitals::wake_up`] when the player presses Wake up.
    Died(Cause),
    Note(Note),
    /// The heat stroke warning above the hotbar comes on (true) or goes.
    HeatWarning(bool),
}

/// What a tick did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tick {
    /// Health taken, by cause, this tick.
    pub damage: Vec<(Cause, f32)>,
    /// Health refilled.
    pub healed: f32,
    pub events: Vec<Event>,
    /// How the place feels, deg C.
    pub feel_c: f32,
}

/// Which survival bars the HUD's left stack shows (design 9): a full bar is
/// hidden, hunger and water only at half or lower.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub health: bool,
    pub stamina: bool,
    pub food: bool,
    pub water: bool,
    pub thermometer: bool,
    pub bubbles: bool,
    /// The heat stroke warning above the hotbar.
    pub heat_warning: bool,
    /// The hypothermia warning above the hotbar (owner, validation pass 3:
    /// "if body temp drops to a certain amount, show the hypothermia
    /// warning").
    pub cold_warning: bool,
}

/// What eating a good did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eaten {
    pub food_fp: f32,
    pub water: f32,
    /// What a hot dish warmed, deg C: the cold strain it took off and the
    /// body's lift; 0 for a raw dish, or a body neither strained nor cold.
    pub warmed_c: f32,
}

impl Vitals {
    /// A new player in a world of `mode`: full bars in Survival, nothing at
    /// all in Explorer (no health, hunger, stamina, water or breath).
    pub fn for_mode(cfg: &SurvivalConfig, mode: WorldMode) -> Option<Self> {
        mode.is_survival().then(|| Self::new(cfg))
    }

    /// Full health, food, water, stamina and breath, at 37 C.
    pub fn new(cfg: &SurvivalConfig) -> Self {
        Self {
            health: cfg.health.max_pts,
            food_fp: f64::from(cfg.food.start_fp),
            water: f64::from(cfg.water.start),
            stamina: Stamina::full(&cfg.stamina),
            breath: Breath::full(cfg),
            body_c: cfg.body.start_c,
            wet_s: 0.0,
            consciousness: Consciousness::Awake,
            heat_strain_c: 0.0,
            cold_strain_c: 0.0,
        }
    }

    /// Waking after a death (design 8): full health, half hunger, full
    /// breath, `water.wake` water.
    pub fn wake_up(&mut self, cfg: &SurvivalConfig) {
        *self = Self {
            food_fp: f64::from(cfg.food.wake_fp),
            water: f64::from(cfg.water.wake),
            ..Self::new(cfg)
        };
    }

    pub fn state(&self, cfg: &SurvivalConfig) -> BodyState {
        BodyState::of(&cfg.body, self.body_c)
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0.0
    }

    /// One tick of `dt` seconds of play.
    pub fn tick(&mut self, cfg: &SurvivalConfig, c: &Conditions, dt: f32) -> Tick {
        let mut out = Tick::default();
        if self.is_dead() || dt <= 0.0 || !dt.is_finite() {
            return out;
        }
        if let Some(wake) = self.consciousness.step(cfg, dt) {
            out.events.push(Event::Woke(wake));
        }
        let out_cold = self.consciousness.is_out();
        let was_state = self.state(cfg);
        let warned = was_state.heat_warning();
        let was_fed = (self.food_fp as f32) >= cfg.health.hungry_below_fp;
        // Health drains from an empty bar: said once as it empties, before
        // the first point is lost (overnight engagement pass).
        let had_food = self.food_fp > 0.0;
        let had_water = self.water > 0.0;

        // Wet, and how the place feels.
        let mut wet = Wet { left_s: self.wet_s };
        let soaking = c.exposure.in_water || c.exposure.rain_on;
        let by_fire = temperature::near_fire(&cfg.body, &c.exposure.fires);
        wet.step(&cfg.body, soaking, by_fire, dt);
        self.wet_s = wet.left_s;
        let mut exposure = c.exposure.clone();
        exposure.wet = wet.is_wet() && !exposure.in_water;
        let mut feel = temperature::feel(&cfg.body, &exposure);
        if c.asleep {
            let pull = if by_fire || exposure.sheltered {
                cfg.sleep.warmed_pull
            } else {
                cfg.sleep.bedroll_pull
            };
            feel += (cfg.sleep.feel_c - feel) * pull;
        }
        out.feel_c = feel;
        let shivering = self.state(cfg).shivering();
        let (food, water) = (self.food_fp as f32, self.water as f32);

        // Stamina and food. Lying out cold spends nothing.
        let effort = if out_cold || c.asleep {
            Effort::None
        } else {
            c.effort
        };
        let (water_mult, food_mult) = if c.asleep {
            (cfg.sleep.water_mult, cfg.sleep.food_mult)
        } else {
            (1.0, 1.0)
        };
        let st = self.stamina.step(&cfg.stamina, effort, food, shivering, dt);
        if st.became_winded {
            out.events.push(Event::Winded);
        }
        if st.recovered {
            out.events.push(Event::Recovered);
        }
        let burn =
            f64::from(idle_burn_fp_per_s(cfg, shivering) * food_mult * dt) + f64::from(st.food_fp);
        self.food_fp = (self.food_fp - burn).clamp(0.0, f64::from(cfg.food.max_fp));

        // Water.
        let drain = f64::from(drain_per_s(cfg, feel, effort.is_hard()) * water_mult * dt);
        self.water = (self.water - drain).max(0.0);
        if let Some(note) = thirst_note(cfg, water, self.water as f32) {
            out.events.push(Event::Note(note));
        }

        // Body temperature.
        let dry = (self.water as f32) < cfg.water.dry_below && !c.asleep;
        let (heat, cold) = temperature::step_strains(
            &cfg.body,
            self.heat_strain_c,
            self.cold_strain_c,
            &temperature::StrainInput {
                feel_c: feel,
                water: self.water as f32,
                wet: exposure.wet || exposure.in_water,
                hungry: (self.food_fp as f32) < cfg.health.hungry_below_fp,
                still: c.still || out_cold,
                hard: effort.is_hard(),
                warmed: by_fire || exposure.sheltered,
            },
            dt,
        );
        self.heat_strain_c = heat;
        self.cold_strain_c = cold;
        let target =
            temperature::target_c(cfg, feel, dry, effort.is_hard(), out_cold) + heat - cold;
        let target = if out_cold {
            target.min(cfg.pass_out.cool_to_c)
        } else {
            target
        };
        self.body_c =
            temperature::approach_watered(&cfg.body, self.body_c, target, self.water as f32, dt);
        let state = self.state(cfg);
        if state == BodyState::Stroke && !out_cold {
            out.damage.push((Cause::HeatStroke, cfg.body.stroke_pts));
            self.heat_strain_c = self.heat_strain_c.min(cfg.body.heat_strain.after_stroke_c);
            // The stroke takes the body down to `cool_to_c` at once, out of
            // exhaustion's drain, so the player wakes with time to find
            // water (run 13: held at 39.8 C it bled to death while out).
            self.body_c = self.body_c.min(cfg.pass_out.cool_to_c);
            self.consciousness = Consciousness::pass_out(cfg);
            out.events.push(Event::PassedOut);
        }
        // A plain note the moment the body crosses into a worse state.
        let note = match (was_state, state) {
            (BodyState::Fine | BodyState::Cool, BodyState::Hot) => Some(Note::Hot),
            (BodyState::Fine | BodyState::Cool, BodyState::Cold) => Some(Note::Cold),
            (BodyState::Cold, BodyState::Hypothermia) => Some(Note::Freezing),
            _ => None,
        };
        if let Some(note) = note {
            out.events.push(Event::Note(note));
        }
        if was_fed && (self.food_fp as f32) < cfg.health.hungry_below_fp {
            out.events.push(Event::Note(Note::Hungry));
        }
        if had_food && self.food_fp <= 0.0 {
            out.events.push(Event::Note(Note::Starving));
        }
        if had_water && self.water <= 0.0 {
            out.events.push(Event::Note(Note::Dehydrated));
        }
        if state.heat_warning() != warned {
            out.events.push(Event::HeatWarning(state.heat_warning()));
        }
        match state {
            BodyState::Exhaustion => out.damage.push((Cause::Heat, cfg.body.hurt_per_s * dt)),
            BodyState::Hypothermia => out.damage.push((Cause::Cold, cfg.body.hurt_per_s * dt)),
            _ => {}
        }

        // Breath.
        let floats = self.stamina.limits(&cfg.stamina).floats
            || self
                .consciousness
                .control(cfg, c.in_deep_water)
                .floats_face_up;
        let air = if c.in_cabin {
            Air::Cabin
        } else if c.thin_air {
            Air::Thin
        } else {
            head_air(c.head_in_water, floats)
        };
        let had_air = self.breath.breath_s >= low_air_s(cfg);
        let short = self.breath.step(cfg, air, dt);
        if had_air && self.breath.breath_s < low_air_s(cfg) {
            out.events.push(Event::Note(Note::LowAir));
        }
        if short > 0.0 {
            let cause = if air == Air::Thin {
                Cause::Suffocation
            } else {
                Cause::Drowning
            };
            out.damage.push((cause, short));
        }

        // Empty bars.
        for (cause, per_s) in empty_bar_drain(cfg, self.food_fp as f32, self.water as f32) {
            if per_s > 0.0 {
                out.damage.push((cause, per_s * dt));
            }
        }

        // Health: the harm, or else the refill.
        let harm: f32 = out.damage.iter().map(|(_, pts)| pts).sum();
        if harm > 0.0 {
            self.health = (self.health - harm).max(0.0);
        } else {
            let heal = (regen_pts_per_s(cfg, self.food_fp as f32, self.water as f32) * dt)
                .min(cfg.health.max_pts - self.health);
            self.health += heal;
            out.healed = heal;
        }
        if self.is_dead() {
            let cause = out
                .damage
                .iter()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(Cause::Fall, |(cause, _)| *cause);
            out.events.push(Event::Died(cause));
        }
        out
    }

    /// A hit from outside the tick (a fall, a creature, a townsperson): its
    /// damage lands, and a passed-out player wakes.
    pub fn hit(&mut self, cfg: &SurvivalConfig, cause: Cause, pts: f32) -> Vec<Event> {
        let mut events = Vec::new();
        if self.is_dead() || pts.is_nan() || pts <= 0.0 {
            return events;
        }
        if self.consciousness.wake(cfg) {
            events.push(Event::Woke(Wake::Hit));
        }
        self.health = (self.health - pts).max(0.0);
        if self.is_dead() {
            events.push(Event::Died(cause));
        }
        events
    }

    /// Another player held use on this one for `revive_hold_s` with water
    /// in hand (design 14): awake, dazed, + `revive_water`.
    pub fn revive(&mut self, cfg: &SurvivalConfig) -> bool {
        if self.consciousness.wake(cfg) {
            self.water =
                (self.water + f64::from(cfg.pass_out.revive_water)).min(f64::from(cfg.water.max));
            true
        } else {
            false
        }
    }

    /// Eating `good` at `stars`: its food (design 4) and its water (milk,
    /// fruit, stew). The buff is `cooking`'s, in both modes.
    pub fn eat(&mut self, cfg: &SurvivalConfig, good: &str, stars: u8) -> Eaten {
        let food = fills(cfg, good, stars)
            .unwrap_or(0.0)
            .min(cfg.food.max_fp - self.food_fp as f32);
        let water = eaten_water(cfg, good).min(cfg.water.max - self.water as f32);
        self.food_fp += f64::from(food);
        self.water += f64::from(water);
        // Warm food warms (2026-12-01): a hot dish takes cold strain off
        // and lifts a cold body a little at once, never past 37 C.
        let cs = &cfg.body.cold_strain;
        let hot = cs
            .warm_foods
            .iter()
            .any(|f| f == crate::survival::hunger::food_code(good));
        let mut warmed = 0.0;
        if hot {
            warmed = self.cold_strain_c.min(cs.warm_meal_c);
            self.cold_strain_c -= warmed;
            if self.body_c < 37.0 {
                let lifted = (self.body_c + cs.warm_meal_body_c).min(37.0);
                warmed += lifted - self.body_c;
                self.body_c = lifted;
            }
        }
        Eaten {
            food_fp: food,
            water,
            warmed_c: warmed,
        }
    }

    /// A sip's water into the bar.
    pub fn drink(&mut self, cfg: &SurvivalConfig, sip: &Sip) {
        self.water = (self.water + f64::from(sip.water)).min(f64::from(cfg.water.max));
    }

    /// A one-off spend of stamina (a jump, a climb, a throw).
    pub fn burst(&mut self, cfg: &SurvivalConfig, burst: Burst) -> Option<Event> {
        self.stamina
            .burst(&cfg.stamina, burst)
            .became_winded
            .then_some(Event::Winded)
    }

    /// What the walker may do: winded's limits and the pass-out's control.
    pub fn limits(&self, cfg: &SurvivalConfig, in_deep_water: bool) -> (Limits, Control) {
        (
            self.stamina.limits(&cfg.stamina),
            self.consciousness.control(cfg, in_deep_water),
        )
    }

    /// Which bars the HUD shows (design 9). The thermometer also shows while
    /// the body is more than `THERMOMETER_OFF_C` off normal, so a cooling or
    /// warming body is seen before it is cold or hot (owner, validation pass
    /// 3: "if body temp is going down we should see that on the ui").
    pub fn shown(&self, cfg: &SurvivalConfig) -> Shown {
        let state = self.state(cfg);
        Shown {
            health: self.health < cfg.health.max_pts,
            stamina: self.stamina.pts < cfg.stamina.max_pts,
            food: self.food_fp as f32 <= cfg.food.max_fp / 2.0,
            water: self.water as f32 <= cfg.water.max / 2.0,
            thermometer: state.shown() || (self.body_c - NORMAL_BODY_C).abs() > THERMOMETER_OFF_C,
            bubbles: self.breath.shown(cfg),
            heat_warning: state.heat_warning(),
            cold_warning: state == crate::survival::temperature::BodyState::Hypothermia,
        }
    }
}

/// The breath left, s, under which "Low on air" is said: a third of it.
fn low_air_s(cfg: &SurvivalConfig) -> f32 {
    cfg.breath.under_s / 3.0
}

/// The body's normal temperature, C.
pub const NORMAL_BODY_C: f32 = 37.0;
/// How far off normal the body is before the thermometer shows, C.
pub const THERMOMETER_OFF_C: f32 = 0.3;

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> SurvivalConfig {
        SurvivalConfig::shipped()
    }

    /// An emptying bar is said once, as it empties (overnight pass).
    #[test]
    fn the_bars_emptying_are_said_once() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        v.food_fp = 0.0001;
        v.water = 0.0001;
        let notes = |t: &Tick| {
            t.events
                .iter()
                .filter_map(|e| match e {
                    Event::Note(n) => Some(*n),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let first = v.tick(&cfg, &Conditions::default(), 1.0);
        assert!(notes(&first).contains(&Note::Starving));
        assert!(notes(&first).contains(&Note::Dehydrated));
        let next = v.tick(&cfg, &Conditions::default(), 1.0);
        assert!(!notes(&next).contains(&Note::Starving));
        assert!(!notes(&next).contains(&Note::Dehydrated));
    }

    /// Warm food warms (2026-12-01): a hot dish takes cold strain off and
    /// lifts a cold body; raw food does neither; a warm body is not lifted.
    #[test]
    fn a_hot_dish_warms_a_cold_body_and_raw_food_does_not() {
        let cfg = cfg();
        let cs = &cfg.body.cold_strain;
        let mut v = Vitals::new(&cfg);
        v.food_fp = 10.0;
        v.cold_strain_c = 3.0;
        v.body_c = 35.0;
        let raw = v.eat(&cfg, "raw-meat", 1);
        assert_eq!(raw.warmed_c, 0.0);
        assert_eq!(v.cold_strain_c, 3.0);
        let hot = v.eat(&cfg, "roast-meat", 1);
        assert!((v.cold_strain_c - (3.0 - cs.warm_meal_c)).abs() < 1e-5);
        assert!((v.body_c - (35.0 + cs.warm_meal_body_c)).abs() < 1e-5);
        assert!((hot.warmed_c - (cs.warm_meal_c + cs.warm_meal_body_c)).abs() < 1e-5);
        let mut warm = Vitals::new(&cfg);
        let none = warm.eat(&cfg, "meat-stew", 1);
        assert_eq!(none.warmed_c, 0.0);
        assert_eq!(warm.body_c, cfg.body.start_c);
    }

    fn desert_noon() -> Conditions {
        Conditions {
            exposure: Exposure {
                air_c: 38.0,
                sunlight_wm2: 900.0,
                humidity: 0.15,
                wind_mps: 2.0,
                ..Exposure::default()
            },
            ..Conditions::default()
        }
    }

    fn run(v: &mut Vitals, cfg: &SurvivalConfig, c: &Conditions, secs: f32) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..(secs * 10.0).round() as usize {
            events.extend(v.tick(cfg, c, 0.1).events);
        }
        events
    }

    #[test]
    fn explorer_has_no_bars() {
        assert_eq!(Vitals::for_mode(&cfg(), WorldMode::Explorer), None);
        assert!(Vitals::for_mode(&cfg(), WorldMode::Survival).is_some());
    }

    #[test]
    fn time_with_the_game_closed_changes_nothing() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        run(&mut v, &cfg, &desert_noon(), 120.0);
        let quit = v.clone();
        // Saved, a day passes with the game closed, opened again: the same.
        let text = ron::to_string(&quit).unwrap();
        let mut back: Vitals = ron::from_str(&text).unwrap();
        assert_eq!(back, quit);
        // And a tick of no play time is no change.
        back.tick(&cfg, &desert_noon(), 0.0);
        assert_eq!(back, quit);
    }

    #[test]
    fn hunger_drains_at_the_idle_rate_and_health_refills() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        v.health = 50.0;
        let calm = Conditions {
            exposure: Exposure {
                air_c: 18.0,
                ..Exposure::default()
            },
            ..Conditions::default()
        };
        run(&mut v, &cfg, &calm, 60.0);
        assert!(
            (100.0 - v.food_fp - 60.0 / 45.0).abs() < 0.01,
            "{}",
            v.food_fp
        );
        assert!((v.health - 65.0).abs() < 0.01, "{}", v.health);
        // Hungry, half the refill.
        v.food_fp = 20.0;
        let before = v.health;
        run(&mut v, &cfg, &calm, 40.0);
        assert!((v.health - before - 5.0).abs() < 0.01);
    }

    #[test]
    fn starving_drains_health_a_point_every_ten_seconds() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        v.food_fp = 0.0;
        let calm = Conditions {
            exposure: Exposure {
                air_c: 18.0,
                ..Exposure::default()
            },
            ..Conditions::default()
        };
        run(&mut v, &cfg, &calm, 100.0);
        assert!((v.health - 90.0).abs() < 0.01, "{}", v.health);
    }

    #[test]
    fn low_air_is_said_once_on_a_dive() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        let under = Conditions {
            head_in_water: true,
            ..desert_noon()
        };
        let said = |events: &[Event]| {
            events
                .iter()
                .filter(|e| matches!(e, Event::Note(Note::LowAir)))
                .count()
        };
        let early = run(&mut v, &cfg, &under, cfg.breath.under_s * 0.5);
        assert_eq!(said(&early), 0, "not with half the breath left");
        let late = run(&mut v, &cfg, &under, cfg.breath.under_s * 0.4);
        assert_eq!(said(&late), 1, "once, as a third is left");
    }

    #[test]
    fn a_long_dive_drains_health_and_surfacing_refills_breath() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        let dive = Conditions {
            head_in_water: true,
            in_deep_water: true,
            exposure: Exposure {
                air_c: 20.0,
                in_water: true,
                ..Exposure::default()
            },
            ..Conditions::default()
        };
        run(&mut v, &cfg, &dive, 40.0);
        assert!((v.health - 50.0).abs() < 0.5, "{}", v.health);
        let surfaced = Conditions {
            head_in_water: false,
            ..dive
        };
        run(&mut v, &cfg, &surfaced, 3.0);
        assert!((v.breath.breath_s - cfg.breath.under_s).abs() < 1e-3);
    }

    #[test]
    fn a_dry_water_bar_in_the_desert_sun_passes_out() {
        // Water below `dry_below` heats the body at the dry rate. It is held
        // just above empty here; the empty bar is the next test.
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        let mut events = Vec::new();
        let mut t = 0.0;
        while !events.contains(&Event::PassedOut) && t < 900.0 {
            v.water = 10.0;
            events.extend(v.tick(&cfg, &desert_noon(), 0.1).events);
            t += 0.1;
        }
        assert!(events.contains(&Event::PassedOut), "never passed out");
        assert!(events.contains(&Event::HeatWarning(true)));
        // The strains make it sooner than design 13's 7.8 min alone.
        assert!(t / 60.0 < 8.1 && t > 120.0, "{t} s");
        assert!(v.body_c <= cfg.pass_out.cool_to_c && v.consciousness.is_out());
        // The blow and the exhaustion's drain.
        assert!(v.health < 100.0 - cfg.body.stroke_pts && v.health > 0.0);
        // Out for 30 s, cooling: it wakes dazed.
        let later = run(&mut v, &cfg, &desert_noon(), 30.0);
        assert!(later.contains(&Event::Woke(Wake::Time)));
        assert!(matches!(v.consciousness, Consciousness::Dazed { .. }));
        assert!(v.body_c < 40.0);
    }

    #[test]
    fn an_empty_water_bar_drains_health_slowly() {
        let cfg = cfg();
        let mild = Conditions::default();
        let mut dry = Vitals::new(&cfg);
        let mut watered = Vitals::new(&cfg);
        dry.health = 50.0;
        watered.health = 50.0;
        for _ in 0..1200 {
            dry.water = 0.0;
            dry.food_fp = f64::from(cfg.food.max_fp);
            watered.food_fp = f64::from(cfg.food.max_fp);
            dry.tick(&cfg, &mild, 0.1);
            watered.tick(&cfg, &mild, 0.1);
        }
        assert!(dry.health < 50.0, "120 s dry costs health: {}", dry.health);
        assert!(dry.health > 35.0, "and only slowly: {}", dry.health);
        assert!(
            watered.health >= 50.0,
            "a watered body does not: {}",
            watered.health
        );
    }

    #[test]
    fn an_empty_water_bar_in_the_desert_sun_has_the_stroke_before_it_kills() {
        // design "As built": the empty bar's drain is halved (1 pt every
        // 12 s), so the stroke comes first (about 7.8 min) and the player
        // is still alive when it does.
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        let mut events = Vec::new();
        let mut t = 0.0;
        while !events.contains(&Event::PassedOut) && !v.is_dead() && t < 900.0 {
            v.water = 0.0;
            events.extend(v.tick(&cfg, &desert_noon(), 0.1).events);
            t += 0.1;
        }
        assert!(events.contains(&Event::PassedOut), "died first at {t} s");
        assert!(!v.is_dead(), "{}", v.health);
        // The strains make it sooner than design 13's 7.8 min alone.
        assert!(t / 60.0 < 8.1 && t > 120.0, "{t} s");
    }

    #[test]
    fn a_watered_body_in_the_desert_never_has_a_stroke() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        for _ in 0..60 {
            let events = run(&mut v, &cfg, &desert_noon(), 60.0);
            assert!(!events.contains(&Event::PassedOut));
            // Drinking from a river now and then.
            while v.water < 90.0 {
                let sip = super::super::water::sip(
                    &cfg,
                    super::super::water::WaterSource::Fresh,
                    v.water as f32,
                );
                v.drink(&cfg, &sip);
            }
        }
        assert!(v.body_c < cfg.body.exhaustion_c && v.body_c > cfg.body.hot_c);
    }

    /// Past either end of the body's range health drains: heat exhaustion
    /// in the desert sun, hypothermia on a tundra night.
    #[test]
    fn past_either_end_health_drains() {
        let cfg = cfg();
        let mut hot = Vitals::new(&cfg);
        hot.body_c = cfg.body.exhaustion_c + 0.1;
        run(&mut hot, &cfg, &desert_noon(), 2.0);
        assert_eq!(hot.state(&cfg), BodyState::Exhaustion);
        assert!(hot.health < cfg.health.max_pts, "{}", hot.health);
        let mut cold = Vitals::new(&cfg);
        cold.body_c = cfg.body.hypothermia_c - 1.0;
        let night = Conditions {
            exposure: Exposure {
                air_c: -30.0,
                wind_mps: 8.0,
                ..Exposure::default()
            },
            ..Conditions::default()
        };
        run(&mut cold, &cfg, &night, 5.0);
        assert_eq!(cold.state(&cfg), BodyState::Hypothermia);
        assert!(cold.health < cfg.health.max_pts, "{}", cold.health);
    }

    #[test]
    fn a_hit_wakes_and_its_damage_lands() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        v.consciousness = Consciousness::pass_out(&cfg);
        let events = v.hit(&cfg, Cause::Creature, 8.0);
        assert_eq!(events, vec![Event::Woke(Wake::Hit)]);
        assert_eq!(v.health, 92.0);
        assert!(matches!(v.consciousness, Consciousness::Dazed { .. }));
        // A revive with water.
        v.consciousness = Consciousness::pass_out(&cfg);
        v.water = 10.0;
        assert!(v.revive(&cfg));
        assert_eq!(v.water, 30.0);
    }

    #[test]
    fn a_stroke_in_deep_water_floats_and_does_not_drown() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        v.consciousness = Consciousness::pass_out(&cfg);
        let lake = Conditions {
            head_in_water: true,
            in_deep_water: true,
            exposure: Exposure {
                air_c: 38.0,
                in_water: true,
                ..Exposure::default()
            },
            ..Conditions::default()
        };
        assert!(v.limits(&cfg, true).1.floats_face_up);
        let before = v.health;
        run(&mut v, &cfg, &lake, 29.0);
        assert_eq!(v.breath.breath_s, cfg.breath.under_s);
        assert!(v.health >= before);
    }

    #[test]
    fn a_winded_swimmer_floats_and_breathes() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        let swim = Conditions {
            effort: Effort::Swim,
            in_deep_water: true,
            exposure: Exposure {
                air_c: 20.0,
                in_water: true,
                ..Exposure::default()
            },
            ..Conditions::default()
        };
        let events = run(&mut v, &cfg, &swim, 130.0);
        assert!(events.contains(&Event::Winded));
        assert!(v.limits(&cfg, true).0.floats);
        // Water over the head's cell: a winded swimmer floats head out and
        // does not drown.
        let over = Conditions {
            head_in_water: true,
            ..swim
        };
        run(&mut v, &cfg, &over, 5.0);
        assert!((v.breath.breath_s - cfg.breath.under_s).abs() < 1e-3);
        assert!(!v.is_dead());
    }

    #[test]
    fn dying_and_waking_up() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        let events = v.hit(&cfg, Cause::Fall, 150.0);
        assert_eq!(events, vec![Event::Died(Cause::Fall)]);
        assert!(v.is_dead());
        v.wake_up(&cfg);
        assert_eq!((v.health, v.food_fp), (100.0, 50.0));
        assert_eq!(v.breath, Breath::full(&cfg));
    }

    #[test]
    fn the_hud_hides_full_bars_and_shows_food_and_water_from_half() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        v.food_fp = 60.0;
        let s = v.shown(&cfg);
        assert!(!(s.health || s.stamina || s.food || s.water || s.thermometer || s.bubbles));
        v.food_fp = 40.0;
        assert!(v.shown(&cfg).food);
        v.body_c = 39.6;
        assert!(v.shown(&cfg).heat_warning && v.shown(&cfg).thermometer);
    }

    #[test]
    fn the_thermometer_shows_while_the_body_cools_and_hides_at_normal() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        assert!(!v.shown(&cfg).thermometer);
        v.body_c = 36.6;
        assert!(v.shown(&cfg).thermometer, "cooling");
        v.body_c = 37.4;
        assert!(v.shown(&cfg).thermometer, "warming");
        v.body_c = 37.1;
        assert!(!v.shown(&cfg).thermometer, "back near normal");
        assert!(!v.shown(&cfg).cold_warning);
        v.body_c = cfg.body.hypothermia_c - 0.1;
        assert!(v.shown(&cfg).cold_warning, "hypothermia warned");
        v.body_c = cfg.body.hypothermia_c + 0.05;
        assert!(!v.shown(&cfg).cold_warning, "cold, not yet hypothermia");
    }

    #[test]
    fn meals_fill_food_and_stew_fills_water() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        v.food_fp = 10.0;
        v.water = 10.0;
        let e = v.eat(&cfg, "meat-stew", 1);
        assert_eq!((e.food_fp, e.water), (45.0, 20.0));
        assert_eq!((v.food_fp, v.water), (55.0, 30.0));
    }

    /// The generated desert's day as measured in run 7: feel about 19.3 C.
    fn game_desert() -> Conditions {
        Conditions {
            exposure: Exposure {
                air_c: 14.4,
                sunlight_wm2: 820.0,
                humidity: 0.4,
                wind_mps: 1.0,
                ..Exposure::default()
            },
            ..Conditions::default()
        }
    }

    /// A desert noon past the owner's 90 F (validation pass 4): feel about
    /// 35 C. The generated desert's day measured 19.3 C (run 7), under it.
    fn hot_desert() -> Conditions {
        Conditions {
            exposure: Exposure {
                air_c: 31.0,
                sunlight_wm2: 820.0,
                humidity: 0.2,
                wind_mps: 1.0,
                ..Exposure::default()
            },
            ..Conditions::default()
        }
    }

    /// The tundra at night: feel about 3 C.
    fn tundra_night() -> Conditions {
        Conditions {
            exposure: Exposure {
                air_c: 3.0,
                humidity: 0.6,
                ..Exposure::default()
            },
            ..Conditions::default()
        }
    }

    const HOUR: f32 = crate::daylight::DAY_S / 24.0;

    #[test]
    fn dehydrated_in_the_desert_day_reaches_heat_stroke_within_five_hours() {
        let cfg = cfg();
        // "Heat stroke is only 90 + low water" (owner): the measured 19.3 C
        // desert day never does it.
        let mild = game_desert();
        let feel = temperature::feel(&cfg.body, &mild.exposure);
        assert!((feel - 19.3).abs() < 0.3, "{feel}");
        let mut v = Vitals::new(&cfg);
        for _ in 0..(8.0 * HOUR) as usize {
            v.water = 5.0;
            assert!(!v.tick(&cfg, &mild, 1.0).events.contains(&Event::PassedOut));
        }
        let c = hot_desert();
        let feel = temperature::feel(&cfg.body, &c.exposure);
        assert!(feel >= 32.2, "{feel}");
        let mut v = Vitals::new(&cfg);
        let (mut t, mut events) = (0.0, Vec::new());
        while !events.contains(&Event::PassedOut) && t < 8.0 * HOUR {
            v.water = 5.0;
            events.extend(v.tick(&cfg, &c, 0.1).events);
            t += 0.1;
        }
        assert!(events.contains(&Event::PassedOut), "body {}", v.body_c);
        assert!(t > 2.0 * HOUR && t < 5.0 * HOUR, "{} h", t / HOUR);
        assert!(v.health > 0.0);
    }

    #[test]
    fn watered_in_the_desert_day_stays_near_37() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        for _ in 0..(8.0 * HOUR) as usize {
            v.water = 80.0;
            v.tick(&cfg, &game_desert(), 1.0);
        }
        assert!((v.body_c - 37.0).abs() < 0.3, "{}", v.body_c);
        assert_eq!(v.heat_strain_c, 0.0);
    }

    #[test]
    fn drinking_and_the_night_bring_a_hot_body_back() {
        let cfg = cfg();
        let mut v = Vitals::new(&cfg);
        for _ in 0..(3.0 * HOUR) as usize {
            v.water = 5.0;
            v.tick(&cfg, &hot_desert(), 1.0);
        }
        let hot = v.body_c;
        assert!(hot > 38.0, "{hot}");
        // A drink, still in the sun.
        let mut drunk = v.clone();
        drunk.water = 80.0;
        run(&mut drunk, &cfg, &hot_desert(), 3.0 * HOUR);
        assert!(drunk.body_c < hot - 0.5, "{} from {hot}", drunk.body_c);
        assert_eq!(drunk.heat_strain_c, 0.0);
        // Dry, but the evening comes (feel 12 C).
        let evening = Conditions {
            exposure: Exposure {
                air_c: 12.0,
                ..Exposure::default()
            },
            ..Conditions::default()
        };
        for _ in 0..(5.0 * HOUR) as usize {
            v.water = 5.0;
            v.tick(&cfg, &evening, 1.0);
        }
        assert!(v.body_c < 37.5 && v.heat_strain_c == 0.0, "{}", v.body_c);
    }

    #[test]
    fn wet_hungry_and_still_on_the_tundra_night_reaches_hypothermia() {
        let cfg = cfg();
        let c = Conditions {
            still: true,
            ..tundra_night()
        };
        let mut v = Vitals::new(&cfg);
        v.food_fp = 10.0;
        let mut t = 0.0;
        while v.state(&cfg) != BodyState::Hypothermia && t < 8.0 * HOUR {
            v.wet_s = cfg.body.feel.wet_s;
            v.food_fp = 10.0;
            v.tick(&cfg, &c, 1.0);
            t += 1.0;
        }
        assert_eq!(v.state(&cfg), BodyState::Hypothermia);
        assert!(t > 1.5 * HOUR && t < 4.5 * HOUR, "{} h", t / HOUR);
        // Warmed at a fire it comes back.
        let fire = Conditions {
            exposure: Exposure {
                fires: vec![temperature::FireNear {
                    source: "block:campfire".into(),
                    distance_m: 1.5,
                }],
                ..tundra_night().exposure
            },
            ..tundra_night()
        };
        v.wet_s = 0.0;
        run(&mut v, &cfg, &fire, 4.0 * HOUR);
        assert!(v.body_c > 36.0, "{}", v.body_c);
    }

    #[test]
    fn fed_dry_and_by_a_fire_on_the_tundra_stays_safe() {
        let cfg = cfg();
        let fire = Conditions {
            exposure: Exposure {
                fires: vec![temperature::FireNear {
                    source: "block:campfire".into(),
                    distance_m: 1.5,
                }],
                ..tundra_night().exposure
            },
            still: true,
            ..tundra_night()
        };
        let mut v = Vitals::new(&cfg);
        for _ in 0..(8.0 * HOUR) as usize {
            v.food_fp = 80.0;
            v.tick(&cfg, &fire, 1.0);
        }
        assert!(v.body_c > 36.0, "{}", v.body_c);
        assert_eq!(v.cold_strain_c, 0.0);
    }

    #[test]
    fn a_save_from_before_the_strains_loads_with_none() {
        let cfg = cfg();
        let v = Vitals::new(&cfg);
        let mut ron = ron::to_string(&v).unwrap();
        ron = ron
            .replace(",heat_strain_c:0.0", "")
            .replace(",cold_strain_c:0.0", "");
        assert!(!ron.contains("_strain_c"), "{ron}");
        let back: Vitals = ron::from_str(&ron).unwrap();
        assert_eq!(back, v);
    }

    #[test]
    fn the_measured_tundra_night_hungry_and_still_reaches_hypothermia() {
        // Run 13's tundra at night: air 8.2 C, wind 3 m/s, feel 7.7 C.
        let cfg = cfg();
        let c = Conditions {
            exposure: Exposure {
                air_c: 8.2,
                humidity: 0.82,
                wind_mps: 3.0,
                shaded: true,
                ..Exposure::default()
            },
            still: true,
            ..Conditions::default()
        };
        let mut v = Vitals::new(&cfg);
        let mut t = 0.0;
        while v.state(&cfg) != BodyState::Hypothermia && t < 10.0 * HOUR {
            v.food_fp = 10.0;
            v.tick(&cfg, &c, 1.0);
            t += 1.0;
        }
        assert!(t > 2.0 * HOUR && t < 6.0 * HOUR, "{} h", t / HOUR);
    }

    /// Validation pass 4, the owner's rule: "Heat stroke is only 90 + low
    /// water." No heat strain at 67 F (overcast, water 0) or 89 F (water 0)
    /// or 95 F with water 50; 95 F with water 10 reaches heat stroke.
    #[test]
    fn heat_stroke_is_only_90_f_and_low_water() {
        let cfg = SurvivalConfig::shipped();
        let at = |air_c: f32| Conditions {
            exposure: Exposure {
                air_c,
                ..Exposure::default()
            },
            ..Conditions::default()
        };
        let f_to_c = |f: f32| (f - 32.0) * 5.0 / 9.0;
        for (f, water) in [(67.0, 0.0), (89.0, 0.0), (95.0, 50.0)] {
            let mut v = Vitals::new(&cfg);
            let mut stroke = false;
            for _ in 0..1800 {
                v.water = water;
                let t = v.tick(&cfg, &at(f_to_c(f)), 1.0);
                stroke |= t.events.contains(&Event::PassedOut);
            }
            assert!(
                v.heat_strain_c < 0.01,
                "{f} F water {water}: strain {}",
                v.heat_strain_c
            );
            assert!(!stroke, "{f} F water {water}: heat stroke");
        }
        let mut v = Vitals::new(&cfg);
        let mut when = None;
        for s in 0..1800 {
            v.water = 10.0;
            let t = v.tick(&cfg, &at(f_to_c(95.0)), 1.0);
            if t.events.contains(&Event::PassedOut) {
                when = Some(s);
                break;
            }
        }
        assert!(
            when.is_some(),
            "95 F water 10: no stroke in 30 min, body {}",
            v.body_c
        );
    }
}
