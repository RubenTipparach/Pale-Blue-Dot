//! `crop-water`'s tests: the settings, the plot fields, the closed form, the
//! countdown and the wither, old saves, fertiliser and salt water.

use super::*;
use crate::farming::accept::{self, Refused};
use crate::farming::{Crop, FarmSettings, Plot, Soil, Stage};
use crate::goods::Good;
use crate::inventory::{Item, Slots, Stack};

const DAY: f64 = DAY_S as f64;

/// A temperate cell in a world under the rule since time 0.
const SOIL: Soil = Soil {
    climate: Some(Climate::Temperate),
    since_s: Some(0.0),
};

fn farm() -> FarmSettings {
    FarmSettings::default()
}

fn progress(plot: &Plot, farm: &FarmSettings, t: f64) -> f64 {
    f64::from(plot.growth(farm, SOIL, t).unwrap().progress)
}

/// Days of growth a wheat plot (6 days) has made by `t`.
fn grown_days(plot: &Plot, farm: &FarmSettings, t: f64) -> f64 {
    progress(plot, farm, t) * 6.0
}

/// Task 1.1: `farming.ron`'s water section loads, validates and equals the
/// code's defaults; a bad curve is refused, and zero is a value.
#[test]
fn the_water_settings_load_and_a_bad_curve_is_refused() {
    let file: FarmSettings =
        ron::from_str(include_str!("../../../../../assets/config/farming.ron")).unwrap();
    file.validate().unwrap();
    assert_eq!(file.water, WaterSettings::default());
    let bad = |edit: fn(&mut WaterSettings)| {
        let mut w = WaterSettings::default();
        edit(&mut w);
        w.validate()
    };
    assert!(
        bad(|w| w.curve[0] = (0.0, 0.2)).is_err(),
        "dry grows nothing"
    );
    assert!(bad(|w| w.curve.swap(2, 3)).is_err(), "ascending");
    assert!(
        bad(|w| w.curve.last_mut().unwrap().0 = 0.95).is_err(),
        "ends at 1"
    );
    assert!(bad(|w| w.curve[3].1 = -1.0).is_err(), "no negative rate");
    assert!(bad(|w| w.curve[3].1 = f32::NAN).is_err(), "finite");
    assert!(bad(|w| w.irrigated = 1.5).is_err(), "a level");
    assert!(bad(|w| w.step_hours = 0.0).is_err(), "a period");
    assert!(bad(|w| w.dry_per_day = -0.1).is_err());
    assert!(bad(|w| w.dry_per_day = 0.0).is_ok(), "zero is a value");
    assert!(bad(|w| w.dry_hours = 0.0).is_ok(), "zero is a value");
    assert_eq!(WaterSettings::default().best_band(), (0.55, 0.75));
}

/// Task 1.2: an old plot line reads with none of the new fields, a plot
/// sown under the rule writes none of them, and a watered one round-trips.
#[test]
fn an_old_plot_line_reads_unchanged_and_a_new_one_round_trips() {
    let old: Plot = ron::from_str("(layer:7,crop:Some(\"wheat\"),planted_s:10.0)").unwrap();
    assert_eq!(old, Plot::sown(7, Crop::WHEAT, 10.0));
    assert_eq!(old.moisture, None);
    assert!(!old.withered && !old.irrigated);
    let text = ron::to_string(&old).unwrap();
    for field in ["moisture", "grown_s", "withered", "irrigated"] {
        assert!(!text.contains(field), "{text}");
    }
    let wet = old.watered(&farm(), SOIL, 0.3, DAY / 2.0).unwrap();
    assert!(wet.moisture.is_some());
    assert_eq!(
        wet.planted_s, 10.0,
        "the sowing time is kept for a rollback"
    );
    let back: Plot = ron::from_str(&ron::to_string(&wet).unwrap()).unwrap();
    assert_eq!(back, wet);
}

/// Task 1.3 and the spec's scenarios: dry soil grows nothing, the optimum
/// band grows at 1.5, waterlogged at 0.4, all held by irrigation or by soil
/// that does not dry.
#[test]
fn growth_follows_the_curve() {
    let mut f = farm();
    let held = |m: f32| Plot {
        moisture: Some(m),
        ..Plot::sown(7, Crop::WHEAT, 0.0)
    };
    // A flume holds wheat at 0.65 for a day: a day and a half of growth.
    let flume = Plot {
        irrigated: true,
        ..held(0.65)
    };
    assert!((grown_days(&flume, &f, DAY) - 1.5).abs() < 1e-5);
    // Soil that does not dry, so the level stands.
    f.water.dry_per_day = 0.0;
    assert!((grown_days(&held(1.0), &f, DAY) - 0.4).abs() < 1e-5);
    assert!((grown_days(&held(0.35), &f, DAY) - 1.0).abs() < 1e-5);
    assert_eq!(grown_days(&held(0.0), &f, DAY), 0.0, "dry grows nothing");
    assert_eq!(f.water.rate(0.65), 1.5);
}

/// The drying: temperate soil loses half a level a game day; hot soil one
/// and a half times that, cold 0.7 of it; an irrigated cell never falls
/// below the floor.
#[test]
fn soil_dries_by_its_climate() {
    let f = farm();
    let at = |climate, irrigated| {
        let plot = Plot {
            moisture: Some(0.9),
            irrigated,
            ..Plot::sown(7, Crop::WHEAT, 0.0)
        };
        let soil = Soil { climate, ..SOIL };
        plot.growth(&f, soil, DAY).unwrap().moisture
    };
    assert!((at(Some(Climate::Temperate), false) - 0.4).abs() < 1e-5);
    assert!((at(Some(Climate::Hot), false) - 0.15).abs() < 1e-5);
    assert!((at(Some(Climate::Cold), false) - 0.55).abs() < 1e-5);
    assert!((at(Some(Climate::Hot), true) - 0.65).abs() < 1e-5);
}

/// A season of mixed sources: one hour's step at a time (rain on some
/// hours, the bucket on others, a flume on and off) gives the same plot as
/// reading each quiet stretch in one go, and both match a second-by-second
/// integration of the curve within one second of growth (task 1.3, the
/// spec's "a step over many hours at once").
#[test]
fn the_closed_form_equals_an_hourly_step_over_a_season() {
    let f = farm();
    let w = &f.water;
    let r = Reading {
        water: w,
        dry_rate: w.dry_rate(Some(Climate::Temperate)),
        span_s: 1.0e12,
    };
    let hours = 24 * 20;
    // What happens at the start of each hour, from a fixed little LCG.
    let mut seed = 0x5eed_u64;
    let mut roll = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as u32
    };
    #[derive(Clone, Copy)]
    enum Event {
        Quiet,
        Rain(f32),
        Bucket,
        Irrigate(bool),
    }
    let events: Vec<Event> = (0..hours)
        .map(|_| match roll() % 20 {
            0..=3 => Event::Rain((roll() % 100) as f32 / 100.0),
            4 => Event::Bucket,
            5 => Event::Irrigate(roll() % 2 == 0),
            _ => Event::Quiet,
        })
        .collect();
    let apply = |wet: Wet, e: Event, t: f64| match e {
        Event::Quiet => wet,
        Event::Rain(rain) => wet.add(&r, w.rain_adds(rain, 1.0), t),
        Event::Bucket => wet.add(&r, w.bucket_adds, t),
        Event::Irrigate(on) => wet.irrigate(&r, on, t),
    };
    let start = Wet {
        m: 0.4,
        at_s: 0.0,
        grown_s: 0.0,
        irrigated: false,
        withered: false,
    };
    // Hour by hour, folding every hour.
    let mut hourly = start;
    // Only at the events, read in one go across each quiet stretch.
    let mut jumps = start;
    // Second by second: the moisture stepped, the growth integrated.
    let (mut m, mut grown, mut irrigated) = (0.4_f64, 0.0_f64, false);
    for (h, &e) in events.iter().enumerate() {
        let t = h as f64 * HOUR_S;
        hourly = apply(hourly.fold(&r, t), e, t);
        if !matches!(e, Event::Quiet) {
            jumps = apply(jumps, e, t);
        }
        match e {
            Event::Rain(rain) => m = (m + f64::from(w.rain_adds(rain, 1.0))).min(1.0),
            Event::Bucket => m = (m + f64::from(w.bucket_adds)).min(1.0),
            Event::Irrigate(on) => irrigated = on,
            Event::Quiet => {}
        }
        let floor = if irrigated {
            f64::from(w.irrigated)
        } else {
            0.0
        };
        m = m.max(floor);
        for _ in 0..HOUR_S as u32 {
            let next = (m - r.dry_rate).max(floor);
            grown += 0.5 * (w.rate(m as f32) + w.rate(next as f32));
            m = next;
        }
    }
    let end = hours as f64 * HOUR_S;
    let (a, b) = (hourly.grown_at(&r, end), jumps.grown_at(&r, end));
    // A plot stores its moisture as an f32, so folding every hour rounds
    // it 480 times: well inside the second of growth the rule allows.
    assert!((a - b).abs() < 0.1, "hourly {a} against one go {b}");
    assert!(
        (a - grown).abs() < 1.0,
        "closed {a} against stepped {grown}"
    );
    assert!((hourly.moisture_at(&r, end) - jumps.moisture_at(&r, end)).abs() < 1e-4);
    assert!(a > 0.0);
}

/// Task 1.4, the countdown: a crop sown at 0.4 in temperate soil is dry at
/// 0.8 days, then has 24 game hours; watered at 20 hours it grows on from
/// where it stopped; left, it withers, and the use key clears it for one
/// seed and no produce.
#[test]
fn a_dry_crop_counts_down_then_withers() {
    let f = farm();
    let plot = Plot::sown(7, Crop::WHEAT, 0.0);
    // Dry at 0.8 days (to within the f32 the level is stored as).
    let dry = 0.4 / 0.5 * DAY + 0.01;
    assert_eq!(plot.growth(&f, SOIL, dry - 1.0).unwrap().hours_left, None);
    assert_eq!(plot.growth(&f, SOIL, dry).unwrap().hours_left, Some(24));
    let twenty = dry + 20.0 * HOUR_S;
    let g = plot.growth(&f, SOIL, twenty).unwrap();
    assert_eq!(g.hours_left, Some(4));
    assert_eq!(g.stage, Stage::Sown);
    let stopped = progress(&plot, &f, dry);
    assert_eq!(progress(&plot, &f, twenty), stopped, "no growth while dry");
    // Watered in time: the growth is kept and it grows again.
    let saved = accept::water(&plot, &f, SOIL, &bucket(Good::WATER_BUCKET), twenty).unwrap();
    assert!((progress(&saved, &f, twenty) - stopped).abs() < 1e-6);
    assert!(progress(&saved, &f, twenty + HOUR_S) > stopped);
    assert_eq!(saved.growth(&f, SOIL, twenty).unwrap().hours_left, None);
    assert_ne!(
        saved.stage(&f, SOIL, dry + 25.0 * HOUR_S),
        Some(Stage::Withered)
    );
    // Left dry: withered at 24 hours, for good.
    let gone = dry + 24.0 * HOUR_S;
    assert_eq!(plot.stage(&f, SOIL, gone - 1.0), Some(Stage::Sown));
    assert_eq!(plot.stage(&f, SOIL, gone), Some(Stage::Withered));
    let late = plot.watered(&f, SOIL, 0.3, gone + HOUR_S).unwrap();
    assert!(late.withered, "water after finds it withered");
    assert_eq!(
        late.stage(&f, SOIL, gone + 9.0 * DAY),
        Some(Stage::Withered)
    );
    assert_eq!(
        accept::water(&plot, &f, SOIL, &bucket(Good::WATER_BUCKET), gone).err(),
        Some(Refused::NoWater),
        "the bucket does not water a withered crop"
    );
    assert_eq!(plot.wither_found(&f, SOIL, gone - 1.0), None);
    assert!(plot.wither_found(&f, SOIL, gone).unwrap().withered);
    // The use key clears it: one seed, no produce.
    let (bare, after, crop, produce, seeds) =
        accept::harvest(&plot, &f, SOIL, &Slots::new(), gone).unwrap();
    assert_eq!(bare, Plot::bare(7));
    assert_eq!((crop, produce, seeds), (Crop::WHEAT, 0, 1));
    assert_eq!(after.count(Item::Good(Good::WHEAT_SEED)), 1);
    assert_eq!(after.count(Item::Good(Good::WHEAT)), 0);
}

/// A crop that ripens before it dries out does not wither: it waits ripe.
#[test]
fn a_ripe_crop_does_not_wither() {
    let f = farm();
    let plot = Plot {
        moisture: Some(0.65),
        irrigated: true,
        ..Plot::sown(7, Crop::WHEAT, 0.0)
    };
    let ripe = plot.irrigated_by(&f, SOIL, None, 5.0 * DAY).unwrap();
    assert_eq!(ripe.stage(&f, SOIL, 5.0 * DAY), Some(Stage::Ripe));
    assert_eq!(ripe.stage(&f, SOIL, 50.0 * DAY), Some(Stage::Ripe));
    assert_eq!(ripe.growth(&f, SOIL, 50.0 * DAY).unwrap().hours_left, None);
}

/// Task 1.5 and the spec's "An old field": a plot sown 10 game days before
/// the world's `crop_water` record is at the same stage on load as under
/// the old rule, and does not wither before the record's time plus the
/// drying time plus 24 hours.
#[test]
fn an_old_save_s_crops_are_where_they_were_and_do_not_wither_on_load() {
    let f = farm();
    let since = 20.0 * DAY;
    let soil = Soil {
        climate: Some(Climate::Temperate),
        since_s: Some(since),
    };
    let old = Soil {
        since_s: None,
        ..soil
    };
    // Wheat sown ten days before (ripe by then), and a turnip sown two
    // days before and watered under the old rule.
    let plain: Plot = ron::from_str("(layer:7,crop:Some(\"wheat\"),planted_s:28800.0)").unwrap();
    let watered: Plot =
        ron::from_str("(layer:7,crop:Some(\"turnip\"),planted_s:51840.0,watered_s:Some(52000.0))")
            .unwrap();
    for plot in [&plain, &watered] {
        let now = plot.growth(&f, soil, since).unwrap();
        let then = plot.growth(&f, old, since).unwrap();
        assert_eq!(now.progress, then.progress);
        assert_eq!(now.stage, then.stage);
        assert!((now.moisture - 0.65).abs() < 1e-6);
        assert_eq!(now.hours_left, None);
    }
    assert_eq!(plain.stage(&f, soil, since), Some(Stage::Ripe));
    assert_eq!(plain.stage(&f, soil, since + 30.0 * DAY), Some(Stage::Ripe));
    let drying = 0.65 / 0.5 * DAY;
    let latest = since + drying + 24.0 * HOUR_S;
    assert_ne!(watered.stage(&f, soil, since), Some(Stage::Ripe));
    assert_ne!(watered.stage(&f, soil, latest - 1.0), Some(Stage::Withered));
    // A plot sown after the record starts at the sown moisture.
    let new = Plot::sown(7, Crop::WHEAT, since + DAY);
    assert!((new.growth(&f, soil, since + DAY).unwrap().moisture - 0.4).abs() < 1e-6);
    // A young crop from before: not ripe on load, alive for a day and more.
    let young = Plot::sown(7, Crop::WHEAT, since - DAY);
    assert_eq!(young.stage(&f, soil, since), Some(Stage::Sown));
    assert_ne!(young.stage(&f, soil, since + DAY), Some(Stage::Withered));
    assert_ne!(young.stage(&f, soil, latest - 1.0), Some(Stage::Withered));
    assert_eq!(young.stage(&f, soil, latest), Some(Stage::Withered));
}

/// Task 1.6: fertiliser under the rule adds a third of the growth left and
/// one produce, once.
#[test]
fn fertiliser_adds_a_third_of_the_growth_left() {
    let f = farm();
    let plot = Plot {
        moisture: Some(0.65),
        irrigated: true,
        ..Plot::sown(7, Crop::WHEAT, 0.0)
    };
    // A day at 1.5: a day and a half of six; four and a half left.
    let fed = plot.fed_at(&f, SOIL, DAY).unwrap();
    assert!(fed.fed);
    assert!((fed.grown_s - (1.5 + 4.5 / 3.0) * DAY).abs() < 1e-3);
    assert_eq!(fed.produce(&f, Crop::WHEAT), f.of(Crop::WHEAT).produce + 1);
    assert_eq!(fed.fed_at(&f, SOIL, DAY), None, "once a sowing");
}

fn bucket(good: Good) -> Slots {
    let mut slots = Slots::new();
    slots.set(0, Some(Stack::new(Item::Good(good), 1)));
    slots.select(0);
    slots
}

/// Task 1.7: salt water waters nothing, from the bucket or a flume fed from
/// the sea; fresh water from the bucket adds its share, with no once-a-day
/// limit.
#[test]
fn salt_water_waters_nothing() {
    let f = farm();
    let plot = Plot::sown(7, Crop::WHEAT, 0.0);
    assert_eq!(
        accept::water(&plot, &f, SOIL, &bucket(Good::SEA_BUCKET), 10.0).err(),
        Some(Refused::SaltWater)
    );
    assert_eq!(plot.irrigated_by(&f, SOIL, Some(Source::Salt), 10.0), None);
    let fresh = plot
        .irrigated_by(&f, SOIL, Some(Source::Fresh), 10.0)
        .unwrap();
    assert!(fresh.irrigated);
    let once = accept::water(&plot, &f, SOIL, &bucket(Good::WATER_BUCKET), 10.0).unwrap();
    let twice = accept::water(&once, &f, SOIL, &bucket(Good::WATER_BUCKET), 11.0).unwrap();
    assert!(
        twice.moisture.unwrap() > once.moisture.unwrap(),
        "no daily limit"
    );
    let full = accept::water(&twice, &f, SOIL, &bucket(Good::WATER_BUCKET), 12.0).unwrap();
    assert!(
        (full.moisture.unwrap() - 1.0).abs() < 1e-6,
        "waterlogged at 1"
    );
    assert_eq!(
        accept::water(&full, &f, SOIL, &bucket(Good::WATER_BUCKET), 12.0).err(),
        Some(Refused::NoWater),
        "nothing more to take"
    );
    assert_eq!(
        accept::water(&plot, &f, SOIL, &Slots::new(), 10.0).err(),
        Some(Refused::EmptySlot)
    );
}

/// The spec's "A flume and a storm": a cell under a running flume rained on
/// all day rises past the irrigated level, and its crop slows.
#[test]
fn a_flume_and_a_storm_soak_the_cell() {
    let f = farm();
    let mut plot = Plot::sown(7, Crop::WHEAT, 0.0)
        .irrigated_by(&f, SOIL, Some(Source::Fresh), 0.0)
        .unwrap();
    for h in 0..24 {
        let t = f64::from(h) * HOUR_S;
        plot = plot
            .watered(&f, SOIL, f.water.rain_adds(1.0, 1.0), t)
            .unwrap();
    }
    let g = plot.growth(&f, SOIL, DAY).unwrap();
    assert!(g.moisture > f.water.irrigated);
    assert!(f.water.rate(g.moisture) < 1.5);
    assert_eq!(Band::of(&f.water, g.moisture), Band::Soaked);
}

/// The soil's look by moisture (design 5).
#[test]
fn the_soil_bands_follow_the_curve() {
    let w = WaterSettings::default();
    assert_eq!(Band::of(&w, 0.1), Band::Dry);
    assert_eq!(Band::of(&w, 0.4), Band::Damp);
    assert_eq!(Band::of(&w, 0.65), Band::Ideal);
    assert_eq!(Band::of(&w, 0.95), Band::Soaked);
}

/// A bucket of ten waterings is empty at the tenth, then full again.
#[test]
fn the_bucket_takes_a_tenth_a_watering() {
    let mut b = BucketSips::default();
    for _ in 0..9 {
        let (next, empty) = b.watered_once(4, 10);
        assert!(!empty);
        b = next;
    }
    let (next, empty) = b.watered_once(4, 10);
    assert!(empty);
    assert_eq!(next, BucketSips::default());
}

/// Task 3.5: the wiki page (`tools/wiki/farm_water.py`) says what
/// `farming.ron` says: every curve point, each climate's drying, each
/// source and the countdown, read here from the file the game loads.
#[test]
fn the_wiki_page_matches_farming_ron() {
    let farm: FarmSettings =
        ron::from_str(include_str!("../../../../../assets/config/farming.ron")).unwrap();
    let page = include_str!("../../../../../docs/wiki/farming/water.md");
    let w = &farm.water;
    let pct = |v: f32| format!("{}%", (v * 100.0).round() as i32);
    let mut want: Vec<String> = w
        .curve
        .iter()
        .map(|&(m, r)| format!("| {} | {} |", pct(m), r))
        .collect();
    for (name, scale) in [
        ("Cold", w.dry_scale.cold),
        ("Temperate", w.dry_scale.temperate),
        ("Hot", w.dry_scale.hot),
    ] {
        want.push(format!("| {name} | {} |", pct(w.dry_per_day * scale)));
    }
    let (low, high) = w.best_band();
    want.push(format!("Best at {} to {}.", pct(low), pct(high)));
    want.push(format!(
        "| A new sowing starts at | {} |",
        pct(w.sown_moisture)
    ));
    want.push(format!("+{} |", pct(w.bucket_adds)));
    want.push(format!("+{} |", pct(w.rain_per_hour)));
    want.push(format!("never below {} |", pct(w.irrigated)));
    want.push(format!("has {} game hours", w.dry_hours));
    want.push(format!("{} seed back", w.withered_seeds));
    want.push(format!("watered to {} from then", pct(w.migrated_moisture)));
    for line in want {
        assert!(
            page.contains(&line),
            "the wiki page lacks {line:?}: run tools/wiki/farm_water.py"
        );
    }
}

/// `crop-water` design 11: a full bucket of ten holds ten waterings, each
/// watering one fewer, and a sip of four takes two and a half (rounded down).
#[test]
fn a_bucket_says_the_waterings_it_holds() {
    let mut b = BucketSips::default();
    assert_eq!(b.waterings_left(4, 10), 10);
    for left in (1..10).rev() {
        let (next, empty) = b.watered_once(4, 10);
        assert!(!empty);
        b = next;
        assert_eq!(b.waterings_left(4, 10), left);
    }
    let sipped = BucketSips {
        taken: 1,
        watered: 0,
    };
    assert_eq!(sipped.waterings_left(4, 10), 7);
}

/// `crop-water` design 12: the watering can waters as a full bucket does,
/// an empty one waters nothing; it fills only with fresh water, never pours,
/// and its waterings are its own record's, `can_waterings` of them.
#[test]
fn a_watering_can_waters_never_pours_and_refuses_the_sea() {
    let f = farm();
    let plot = Plot::sown(7, Crop::WHEAT, 0.0);
    let can = accept::water(&plot, &f, SOIL, &bucket(Good::FULL_WATERING_CAN), 10.0).unwrap();
    let by_bucket = accept::water(&plot, &f, SOIL, &bucket(Good::WATER_BUCKET), 10.0).unwrap();
    assert_eq!(can, by_bucket, "a can's watering is a bucket's");
    assert_eq!(
        accept::water(&plot, &f, SOIL, &bucket(Good::WATERING_CAN), 10.0).err(),
        Some(Refused::EmptySlot)
    );
    assert_eq!(
        Vessel::of(Good::FULL_WATERING_CAN),
        Some((Vessel::Can, Fill::Fresh))
    );
    assert_eq!(
        Vessel::of(Good::WATERING_CAN),
        Some((Vessel::Can, Fill::Empty))
    );
    assert_eq!(
        Vessel::of(Good::SEA_BUCKET),
        Some((Vessel::Bucket, Fill::Sea))
    );
    assert_eq!(Vessel::of(Good::FERTILIZER), None);
    assert_eq!(Vessel::Can.filled(false), Some(Good::FULL_WATERING_CAN));
    assert_eq!(Vessel::Can.filled(true), None, "no can of sea water");
    assert_eq!(Vessel::Bucket.filled(true), Some(Good::SEA_BUCKET));
    assert!(Vessel::Bucket.pours() && !Vessel::Can.pours());
    // The right button: a full can never pours, an empty one is refused
    // the sea; the bucket pours and fills at either, as before.
    assert_eq!(
        Vessel::Can.swap(Fill::Fresh, false),
        Err(Unswapped::NeverPours)
    );
    assert_eq!(
        Vessel::Can.swap(Fill::Empty, true),
        Err(Unswapped::SaltWater)
    );
    assert_eq!(
        Vessel::Can.swap(Fill::Empty, false),
        Ok(Good::FULL_WATERING_CAN)
    );
    assert_eq!(Vessel::Bucket.swap(Fill::Sea, false), Ok(Good::BUCKET));
    assert_eq!(Vessel::Bucket.swap(Fill::Empty, true), Ok(Good::SEA_BUCKET));
    assert_eq!(
        Vessel::Bucket.swap(Fill::Empty, false),
        Ok(Good::WATER_BUCKET)
    );
    assert_eq!(Vessel::Can.record(), (CAN_KIND, CAN_SCHEMA));
    assert_ne!(
        CAN_KIND, BUCKET_KIND,
        "a can's waterings never share a bucket's count"
    );
    // Ten waterings use a full can up, sips or none.
    let n = Vessel::Can.waterings(&f);
    assert_eq!(n, 10);
    let mut used = BucketSips::default();
    for k in 1..=n {
        assert_eq!(used.waterings_left(Vessel::Can.sips(4), n), n - k + 1);
        let (next, empty) = used.watered_once(Vessel::Can.sips(4), n);
        assert_eq!(empty, k == n, "watering {k}");
        used = next;
    }
}
