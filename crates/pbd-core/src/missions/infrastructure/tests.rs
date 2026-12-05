use super::*;
use crate::building::site::{SiteChart, Size};
use crate::missions::{Catalog, Happened, Kind, MissionFile, Objective, Standing, recipe_open_in};
use crate::station::{RecipeBook, RecipeFile};

pub(crate) fn shipped_book() -> RecipeBook {
    let mut book =
        ron::from_str::<RecipeFile>(include_str!("../../../../../assets/config/recipes.ron"))
            .unwrap()
            .resolve()
            .unwrap();
    let kitchen = ron::from_str::<crate::cooking::CookingFile>(include_str!(
        "../../../../../assets/config/cooking.ron"
    ))
    .unwrap()
    .resolve()
    .unwrap();
    book.recipes.extend(kitchen.recipes);
    book
}

fn catalog(book: &RecipeBook) -> Catalog {
    let fauna: crate::fauna::FaunaSettings =
        ron::from_str(include_str!("../../../../../assets/config/fauna.ron")).unwrap();
    let land = crate::husbandry::HusbandrySettings::default();
    let fish: Vec<String> = fauna
        .bodies
        .values()
        .flatten()
        .map(|s| s.data_name())
        .collect();
    let animals: Vec<String> = land
        .land
        .values()
        .flatten()
        .map(|s| s.data_name())
        .collect();
    Catalog::new(
        book,
        fish.iter().map(String::as_str),
        animals.iter().map(String::as_str),
    )
}

fn infra_file() -> MissionFile {
    ron::from_str(include_str!(
        "../../../../../assets/config/infrastructure_missions.ron"
    ))
    .unwrap()
}

fn town_file() -> MissionFile {
    ron::from_str(include_str!(
        "../../../../../assets/config/town_missions.ron"
    ))
    .unwrap()
}

pub(crate) fn infra_chain() -> Chain {
    infra_file()
        .resolve_keyed(&catalog(&shipped_book()), "infra_mission")
        .unwrap()
}

fn town_chain() -> Chain {
    town_file()
        .resolve_keyed(&catalog(&shipped_book()), "town_mission")
        .unwrap()
}

fn none(_: &Objective) -> u32 {
    0
}

/// Task 2.1: the shipped tree loads as a strict tree with one root, the
/// moved missions with their objectives, counts and coins, and no id shared
/// with the town tree; every unlock is a recipe or awaited.
#[test]
fn the_shipped_infrastructure_tree_is_a_strict_tree_of_its_own() {
    let book = shipped_book();
    let file = infra_file();
    let chain = infra_chain();
    let town = town_chain();
    assert_eq!(
        chain.missions.len(),
        59,
        "with the four shaft missions (`early-power` design 16.5), the Steam branch's five (`steam-and-coal-power` design 8) and the Railway branch's six (`land-transport` design 32)"
    );
    let roots: Vec<&str> = chain
        .missions
        .iter()
        .filter(|m| m.needs.is_empty())
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(roots, ["grinder"]);
    for m in &chain.missions {
        assert!(m.needs.len() <= 1, "{}", m.id);
        let mut at = m;
        let mut steps = 0;
        while let Some(p) = at.needs.first() {
            at = chain.get(p).expect("a parent in the tree");
            steps += 1;
            assert!(steps < 40, "{} loops", m.id);
        }
        assert_eq!(at.id, "grinder", "{} reaches the root", m.id);
        for code in &m.unlocks {
            assert!(
                book.get(code).is_some()
                    || file.awaited.contains(code)
                    || crate::building::PLAN_RECIPES.iter().any(|(c, _)| c == code),
                "{}: unlocks {code}",
                m.id
            );
        }
        assert!(town.get(&m.id).is_none(), "{} is in both trees", m.id);
    }
    // The moved missions keep their coins (140 between them).
    let moved: u32 = MOVED.iter().map(|id| chain.get(id).unwrap().coins).sum();
    assert_eq!(moved, 140);
    for id in MOVED {
        assert!(chain.get(id).unwrap().pending.is_none(), "{id} is live");
    }
    // Every branch of design 2 is drawn.
    for branch in [
        "stoneworks",
        "roads",
        "walls",
        "town_works",
        "power",
        "automation",
    ] {
        assert!(
            chain.missions.iter().any(|m| m.branch == branch),
            "{branch}"
        );
    }
}

/// Every mission's words are in the locale file under `infra_mission.`,
/// and none of the moved ones' is left under `town_mission.`.
#[test]
fn every_infrastructure_mission_has_its_words() {
    let english = crate::locale::Locale::english();
    for m in &infra_file().missions {
        for part in ["title", "help"] {
            let key = format!("infra_mission.{}.{part}", m.id);
            assert!(english.get(&key).is_some(), "{key}");
        }
        for k in 0..m.objectives.len() {
            let key = format!("infra_mission.{}.objective.{k}", m.id);
            assert!(english.get(&key).is_some(), "{key}");
        }
    }
    for id in MOVED {
        assert!(
            english.get(&format!("town_mission.{id}.title")).is_none(),
            "{id}"
        );
    }
}

/// The roads count as they did in the town tree (`townsfolk` design 45).
#[test]
fn the_moved_roads_count_from_their_events() {
    let chain = infra_chain();
    let mut p = Progress::default();
    for (kind, what, count) in [
        (Kind::Craft, "block:grinder", 1),
        (Kind::Place, "block:grinder", 1),
        (Kind::Craft, "recipe:crushed-stone", 9),
        (Kind::Craft, "block:mixer", 1),
        (Kind::Place, "block:mixer", 1),
        (Kind::Craft, "recipe:mixed-gravel", 8),
        (Kind::Stake, "stake", 2),
        (Kind::Mark, "cell", 8),
        (Kind::Pave, "gravel", 8),
        (Kind::Pave, "joined", 1),
    ] {
        p.record(&chain, &Happened::new(kind, what, count), &none);
    }
    for id in MOVED {
        assert!(p.is_done(id), "{id}");
    }
}

/// Task 3.2: `site` and `raise` count the planner's events; Lay a plot and
/// Raise a building are live, and a palisade counts by its cells.
#[test]
fn a_plot_and_a_building_count_from_the_planner() {
    let chain = infra_chain();
    for id in ["plot", "raise", "palisade", "town-wall", "wall-tower"] {
        assert!(chain.get(id).unwrap().pending.is_none(), "{id} is live");
    }
    let mut p = Progress::default();
    p.done.insert("grinder".into());
    let step = p.record(&chain, &Happened::new(Kind::Site, "cottage", 1), &none);
    assert_eq!(step.done, ["plot"]);
    let step = p.record(&chain, &Happened::new(Kind::Raise, "cottage", 1), &none);
    assert_eq!(step.done, ["raise"]);
    for id in ["crush", "mixer", "gravel"] {
        p.done.insert(id.into());
    }
    p.record(&chain, &Happened::new(Kind::Raise, "palisade", 4), &none);
    assert!(!p.is_done("palisade"));
    let step = p.record(&chain, &Happened::new(Kind::Raise, "palisade", 2), &none);
    assert_eq!(step.done, ["palisade"]);
}

/// What waits in this build: the kinds no system raises yet, each pending
/// and met for what comes after it; the live branches open.
#[test]
fn the_waiting_missions_are_pending_and_block_nothing() {
    let chain = infra_chain();
    // 3.1, 3.3, 3.4, 3.5 and 3.6: raised by the game's rules now; `grow`
    // by town growth's steward.
    for id in [
        "grow",
        "two-towns",
        "wall-gate",
        "walled",
        "street",
        "windmill",
        "grind",
        "water-mill",
        "turn",
        "poles",
        "line",
        "sluice",
        "wind-grinder",
        "motor-grinder",
        "bellows",
        "motor-mixer",
        "mash",
        "hopper",
        "chute",
        "noria",
        "aqueduct",
        "boats",
        "belt",
        "feeder",
        "daylight",
        "gears",
        "millstones",
        "dynamo",
        "line-lamps",
        "ask",
        "commission",
    ] {
        assert!(chain.get(id).unwrap().pending.is_none(), "{id} is live");
    }
    let mut p = Progress::default();
    for id in [
        "grinder",
        "gears",
        "dynamo",
        "water-mill",
        "turn",
        "poles",
        "line",
        "millstones",
        "windmill",
    ] {
        p.done.insert(id.into());
    }
    // The motor grinder waits, and the hopper is open past the windmill
    // (its parent since `early-power` design 16.5; it was the line).
    let hopper = chain.get("hopper").unwrap();
    assert_eq!(p.standing(&chain, hopper), Standing::Open);
}

/// Task 2.3: a world with Pave it done and Join a town half done opens the
/// tree with both as they were, the focus carried, the town record's own
/// missions left behind.
#[test]
fn a_town_record_with_roads_migrates_forward() {
    let mut town = Progress::default();
    for id in [
        "meet",
        "first-trade",
        "first-job",
        "grinder",
        "crush",
        "mixer",
        "gravel",
        "mark",
        "pave",
    ] {
        town.done.insert(id.into());
    }
    town.counts.insert("join".into(), vec![0]);
    town.counts.insert("trade-more".into(), vec![3]);
    town.focus = Some("join".into());
    assert!(opens(&town));
    let record = migrate(&town, 12);
    assert_eq!(record.opened, 12);
    for id in ["grinder", "crush", "mixer", "gravel", "mark", "pave"] {
        assert!(record.progress.is_done(id), "{id}");
    }
    assert!(!record.progress.is_done("join"));
    assert_eq!(record.progress.counts.get("join"), Some(&vec![0]));
    assert!(
        !record.progress.is_done("meet"),
        "the town's own stay there"
    );
    assert!(!record.progress.counts.contains_key("trade-more"));
    assert_eq!(record.progress.focus.as_deref(), Some("join"));
    let chain = infra_chain();
    let join = chain.get("join").unwrap();
    assert_eq!(record.progress.standing(&chain, join), Standing::Open);
    // A world that has not done its first job does not open the tree.
    assert!(!opens(&Progress::default()));
}

/// Coins: a moved mission is paid under the town tree's key, so a road paid
/// before the move is never paid again; a new one under its own.
#[test]
fn a_moved_mission_is_never_paid_twice() {
    let chain = infra_chain();
    let mut purse = Purse::new(0);
    // Paid by the town tree before the move.
    purse.pay_once(Reason::Mission, "town_missions:pave", 30);
    assert_eq!(purse.coins, 30);
    assert_eq!(pay(&chain, &["pave".into()], &mut purse), 0);
    assert_eq!(purse.coins, 30);
    assert_eq!(pay(&chain, &["join".into()], &mut purse), 60);
    assert!(purse.paid.contains("town_missions:join"));
    assert_eq!(pay(&chain, &["plot".into()], &mut purse), 15);
    assert!(purse.paid.contains("infrastructure_missions:plot"));
    assert_eq!(pay(&chain, &["plot".into()], &mut purse), 0);
}

/// Task 2.4: the one open rule asks three trees: the mixer opens with Crush
/// stone in the infrastructure tree, and the grinder and the wheel with the
/// town tree's first job.
#[test]
fn the_unlocks_ask_all_three_trees() {
    let book = shipped_book();
    let starter =
        ron::from_str::<MissionFile>(include_str!("../../../../../assets/config/missions.ron"))
            .unwrap()
            .resolve(&catalog(&book))
            .unwrap();
    let town = town_chain();
    let infra = infra_chain();
    let sp = Progress::default();
    let mut tp = Progress::default();
    let mut ip = Progress::default();
    let open = |tp: &Progress, ip: &Progress, code: &str| {
        recipe_open_in(
            &[(&starter, &sp), (&town, tp), (&infra, ip)],
            code,
            &[],
            false,
        )
    };
    assert!(!open(&tp, &ip, "mixer"));
    assert!(!open(&tp, &ip, "wheel"));
    assert!(!open(&tp, &ip, "grinder"));
    tp.done.insert("first-job".into());
    assert!(
        open(&tp, &ip, "wheel"),
        "the wheel opens with the first job"
    );
    assert!(open(&tp, &ip, "grinder"), "and the grinder with the tree");
    ip.done.insert("crush".into());
    assert!(open(&tp, &ip, "mixer"));
}

fn body(preset: Option<&str>) -> SiteBody {
    SiteBody {
        name: "x".into(),
        preset: preset.map(|p| (p.to_string(), Size::Standard)),
        plan: crate::building::plan::Plan::new("timber"),
        chart: SiteChart {
            origin: 0,
            turn: 0,
            base: 0,
        },
        marked: Default::default(),
        scaffold: Default::default(),
        cleared: false,
        wall: None,
        well: None,
        aqueduct: None,
        yard: None,
        shipyard: None,
        hangar: None,
        bill: 0,
    }
}

/// A site's name for `site` and `raise`: its preset, or `custom`.
#[test]
fn a_site_is_named_by_its_preset() {
    assert_eq!(site_name(&body(Some("inn"))), "inn");
    assert_eq!(site_name(&body(None)), "custom");
    assert_eq!(raised(&body(Some("house"))), ("house".to_string(), 1));
}

/// Task 3.3: the wall presets are plan recipes the Town walls branch
/// unlocks: shut by the one lock rule until their mission is done, and the
/// catalog knows them, so no mission naming them waits.
#[test]
fn the_wall_presets_are_plan_recipes_the_wall_missions_open() {
    let infra = infra_chain();
    for (code, presets) in crate::building::PLAN_RECIPES {
        // Each from a fresh tree: plot opens both the market and the well.
        let mut ip = Progress::default();
        assert!(catalog(&shipped_book()).recipes.contains(*code));
        for p in *presets {
            assert_eq!(crate::building::plan_recipe_of(p), Some(*code));
        }
        let m = infra.unlocked_by(code).expect("a wall mission opens it");
        assert!(m.pending.is_none(), "{} is live", m.id);
        assert!(!recipe_open_in(&[(&infra, &ip)], code, &[], false));
        // A world that already has one keeps it.
        assert!(recipe_open_in(&[(&infra, &ip)], code, &[], true));
        ip.done.insert(m.id.clone());
        assert!(recipe_open_in(&[(&infra, &ip)], code, &[], false));
    }
    assert_eq!(crate::building::plan_recipe_of("cottage"), None);
}

/// Task 3.3: the market's and the well's plan recipes. `plot` opens both;
/// the town tree's well mission asks for a well before the infrastructure
/// tree is open, so the well preset is held open from the moment that
/// mission is open, and a world with a well or a stall keeps its preset.
#[test]
fn the_well_preset_opens_with_the_town_trees_well_mission() {
    use crate::building::plan_recipe_held;
    let infra = infra_chain();
    let ip = Progress::default();
    let none = |_: &str| false;
    for code in ["bp-market", "bp-well"] {
        assert_eq!(infra.unlocked_by(code).map(|m| m.id.as_str()), Some("plot"));
        let held = plan_recipe_held(code, &none, &none);
        assert!(!recipe_open_in(&[(&infra, &ip)], code, &[], held));
    }
    // The town tree's well mission open: the well preset is, the market not.
    let well_open = |m: &str| m == "well";
    assert!(plan_recipe_held("bp-well", &none, &well_open));
    assert!(!plan_recipe_held("bp-market", &none, &well_open));
    // A world with a stall, or a well-house, keeps it.
    assert!(plan_recipe_held(
        "bp-market",
        &|p: &str| p == "trading-post",
        &none
    ));
    assert!(plan_recipe_held(
        "bp-well",
        &|p: &str| p == "well-house",
        &none
    ));
}

/// `early-power` design 16.4 and 16.5: while the build plays phase 4 the
/// electric missions are shelved and the Power branch is mechanical; the
/// electric recipes are held whatever mission names them; a world that
/// already has them keeps them; phase 5 gives the file back as written.
#[test]
fn phase_four_shelves_the_electric_missions_and_holds_their_recipes() {
    let whole = infra_chain();
    let phases = crate::phase::Phases::default();
    let four = whole.gated(&phases);
    let five = whole.gated(&phases.at(5));
    assert_eq!(
        five.missions, whole.missions,
        "phase 5: the file as written"
    );
    assert!(five.later.is_empty() && five.shelved.is_empty());
    let electric = [
        "dynamo",
        "water-mill",
        "turn",
        "poles",
        "line",
        "line-lamps",
        "sluice",
        "motor-grinder",
        "bellows",
        "motor-mixer",
        "daylight",
    ];
    for id in electric {
        assert!(four.get(id).is_none(), "{id} is off the tree");
        assert!(four.shelved.iter().any(|m| m.id == id), "{id} is kept");
    }
    assert_eq!(four.missions.len() + electric.len(), whole.missions.len());
    // What is left is still one strict tree from the grinder.
    for m in &four.missions {
        for need in m.needs.iter().chain(&m.after) {
            assert!(four.get(need).is_some(), "{}: needs {need}", m.id);
        }
    }
    let power: Vec<&str> = four
        .missions
        .iter()
        .filter(|m| m.branch == "power")
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(
        power,
        [
            "gears",
            "millstones",
            "windmill",
            "grind",
            "loaf",
            "mash",
            "wind-grinder",
            "face-wind",
            "shafts",
            "water-wheel",
            "shaft-work"
        ]
    );
    assert_eq!(four.get("hopper").unwrap().needs, ["windmill"]);
    assert_eq!(four.get("noria").unwrap().needs, ["gears"]);
    // A new world: "Cut gears" done opens the millstone and not the wire.
    let mut new_world = Progress::default();
    for id in ["grinder", "gears"] {
        new_world.done.insert(id.into());
    }
    let open = |chain: &Chain, p: &Progress, code: &str, holds: bool| {
        recipe_open_in(&[(chain, p)], code, &[], holds)
    };
    assert!(open(&four, &new_world, "millstone", false));
    for code in [
        "copper-wire",
        "dynamo",
        "water-mill",
        "power-pole",
        "electric-lamp",
        "motor",
        "bellows",
        "electric-stove",
        "boiler",
        "daylight-switch",
        "lever",
        "electric-fence",
    ] {
        assert!(!open(&four, &new_world, code, false), "{code} waits");
        assert!(
            open(&four, &new_world, code, true),
            "{code}: a world that holds it keeps it"
        );
    }
    assert!(open(&five, &new_world, "copper-wire", false), "phase 5");
    assert!(
        !open(&five, &new_world, "power-pole", false),
        "its mission first"
    );
    // The shaft recipes open down the mechanical branch.
    assert!(!open(&four, &new_world, "gearbox", false));
    new_world.done.insert("face-wind".into());
    assert!(open(&four, &new_world, "gearbox", false));
    assert!(open(&four, &new_world, "wooden-shaft", false));
    assert!(!open(&four, &new_world, "water-wheel", false));
    // An old world that wound a dynamo: the shelved mission's own crafts
    // stay open; its done mark is untouched and nothing counts it again.
    let mut old_world = new_world.clone();
    old_world.done.insert("dynamo".into());
    assert!(open(&four, &old_world, "dynamo", false));
    assert!(open(&four, &old_world, "copper-wire", false));
    assert!(!open(&four, &old_world, "power-pole", false));
    let before = old_world.clone();
    let step = old_world.record(
        &four,
        &Happened::new(Kind::Craft, "recipe:dynamo", 1),
        &none,
    );
    assert!(
        step.done.iter().all(|id| !electric.contains(&id.as_str())),
        "a shelved mission is not counted: {:?}",
        step.done
    );
    assert!(
        old_world
            .done
            .difference(&before.done)
            .all(|id| !electric.contains(&id.as_str()))
    );
    assert!(!old_world.counts.contains_key("water-mill"));
    assert!(old_world.is_done("dynamo"), "done stays done");
    // Its coins: paid once under its key, and the gated chain pays none.
    let mut purse = crate::economy::coins::Purse::default();
    assert_eq!(pay(&four, &["dynamo".to_string()], &mut purse), 0);
}

/// `land-transport` task 3.10 (design 32): the Railway branch is six live
/// missions in a chain off the steel, each counting from what the railway
/// raises, and it opens no recipe.
#[test]
fn the_railway_branch_counts_from_the_railways_events() {
    let chain = infra_chain();
    let rail: Vec<&str> = chain
        .missions
        .iter()
        .filter(|m| m.branch == "rail")
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(
        rail,
        [
            "track",
            "freight",
            "engine",
            "coal-cart",
            "run",
            "passengers"
        ]
    );
    let mut needs = "steel";
    for id in &rail {
        let m = chain.get(id).unwrap();
        assert!(m.pending.is_none(), "{id} is live");
        assert_eq!(m.needs, [needs], "{id}");
        // `infrastructure-missions` design 13: the railway behind its
        // missions (it opened nothing before, design 32).
        let opens: &[&str] = match *id {
            "track" => &["wagon", "bp-rail-yard"],
            "freight" => &["tank-engine"],
            "run" => &["coach"],
            _ => &[],
        };
        assert_eq!(m.unlocks, opens, "{id}");
        needs = id;
    }
    let mut p = Progress::default();
    let mut at = chain.get("steel").unwrap();
    p.done.insert(at.id.clone());
    while let Some(parent) = at.needs.first() {
        p.done.insert(parent.clone());
        at = chain.get(parent).unwrap();
    }
    for (kind, what, count, done) in [
        (Kind::Place, "rail-track", 11, None),
        (Kind::Place, "rail-track", 1, Some("track")),
        (Kind::Place, "wagon", 1, Some("freight")),
        (Kind::Place, "tank-engine", 1, Some("engine")),
        (Kind::Drive, "tank-engine", 3, None),
        (Kind::Drive, "tank-engine", 1, Some("coal-cart")),
        (Kind::Travel, "train", 200, Some("run")),
        (Kind::Place, "coach", 1, None),
        (Kind::Haul, "train", 200, Some("passengers")),
    ] {
        let step = p.record(&chain, &Happened::new(kind, what, count), &none);
        assert_eq!(
            step.done.first().map(String::as_str),
            done,
            "{kind:?} {what}"
        );
    }
}

/// The three trees as a phase 4 world of `mode` has them.
fn three_trees(mode: crate::missions::Mode) -> [Chain; 3] {
    let book = shipped_book();
    let phases = crate::phase::Phases::shipped();
    let starter: MissionFile =
        ron::from_str(include_str!("../../../../../assets/config/missions.ron")).unwrap();
    let starter = starter
        .resolve_keyed(&catalog(&book), "mission")
        .unwrap()
        .for_mode(mode)
        .gated(phases);
    [
        starter,
        town_chain().for_mode(mode).gated(phases),
        infra_chain().for_mode(mode).gated(phases),
    ]
}

/// `infrastructure-missions` design 13 (owner, 2026-12-05: "a lot of this
/// stuff should be locked until we've completed the mission to obtain the
/// recipe"): each recipe the audit gave an unlock is shut before its
/// mission and open after, and open whatever its mission in a world that
/// holds what it makes.
#[test]
fn a_locked_recipe_cannot_be_made_before_its_mission_and_can_after() {
    let [starter, town, infra] = three_trees(crate::missions::Mode::Explorer);
    let given = [
        ("bronze-hammer", 0, "smelt"),
        ("iron-hammer", 0, "iron"),
        ("carpenter-bench", 1, "hammer"),
        ("wooden-gear", 2, "grinder"),
        ("axle", 2, "grinder"),
        ("noria", 2, "gears"),
        ("hopper", 2, "windmill"),
        ("coke-oven", 2, "shafts"),
        ("blast-furnace", 2, "shafts"),
        ("glass-kiln", 2, "shafts"),
        ("loom", 2, "shafts"),
        ("tar-kiln", 2, "shafts"),
        ("rolling-mill", 2, "steel"),
        ("rail-track", 2, "steel"),
        ("rail-wheel", 2, "steel"),
        ("advanced-blast-furnace", 2, "roll"),
        ("wagon", 2, "track"),
        ("bp-rail-yard", 2, "track"),
        ("tank-engine", 2, "freight"),
        ("coach", 2, "run"),
    ];
    for (code, tree, mission) in given {
        let mut done = [
            Progress::default(),
            Progress::default(),
            Progress::default(),
        ];
        let open = |done: &[Progress; 3], holds: bool| {
            recipe_open_in(
                &[(&starter, &done[0]), (&town, &done[1]), (&infra, &done[2])],
                code,
                &[],
                holds,
            )
        };
        assert!(!open(&done, false), "{code} is shut in a new world");
        assert!(open(&done, true), "{code}: a world that holds it keeps it");
        done[tree].done.insert(mission.into());
        assert!(open(&done, false), "{code} opens with {mission}");
    }
    // Electric: held for phase 5 whatever the missions.
    let all_done = |c: &Chain| Progress {
        done: c.missions.iter().map(|m| m.id.clone()).collect(),
        ..Progress::default()
    };
    let (a, b, c) = (all_done(&starter), all_done(&town), all_done(&infra));
    assert!(!recipe_open_in(
        &[(&starter, &a), (&town, &b), (&infra, &c)],
        "control-board",
        &[],
        false
    ));
    // The basic starter recipes stay open in a new world.
    let none = Progress::default();
    for code in [
        "fence",
        "gate",
        "door",
        "wood-chest",
        "raft",
        "mallet",
        "stone-hammer",
    ] {
        assert!(
            recipe_open_in(
                &[(&starter, &none), (&town, &none), (&infra, &none)],
                code,
                &[],
                false
            ),
            "{code} is open"
        );
    }
}

type Makes<'a> = &'a dyn Fn(&crate::station::Recipe) -> Vec<String>;
type Opens<'a> = &'a dyn Fn(&str) -> bool;

/// What the world gives without a recipe, though some station also makes
/// it (the grinder's stone): gathered, felled, mined or kept.
const GATHERED: [&str; 10] = [
    "stone",
    "log",
    "fibre",
    "coal",
    "sand",
    "wool",
    "egg",
    "milk",
    "bait",
    "block:stone",
];

/// Whether `name` can be had: gathered (no recipe makes it, or the world
/// gives it) or made by a recipe that can be made.
fn can_have(
    name: &str,
    recipes: &[&crate::station::Recipe],
    makes: Makes,
    open: Opens,
    memo: &mut std::collections::BTreeMap<String, bool>,
) -> bool {
    if GATHERED.contains(&name) {
        return true;
    }
    if let Some(&v) = memo.get(name) {
        return v;
    }
    memo.insert(name.to_string(), false);
    let makers: Vec<&crate::station::Recipe> = recipes
        .iter()
        .copied()
        .filter(|r| makes(r).iter().any(|w| w == name))
        .collect();
    let v = makers.is_empty()
        || makers
            .iter()
            .any(|r| can_make(r, recipes, makes, open, memo));
    memo.insert(name.to_string(), v);
    v
}

/// Whether recipe `r` can be made: open, at a station that can be had,
/// from inputs that can be had.
fn can_make(
    r: &crate::station::Recipe,
    recipes: &[&crate::station::Recipe],
    makes: Makes,
    open: Opens,
    memo: &mut std::collections::BTreeMap<String, bool>,
) -> bool {
    use crate::inventory::Item;
    use crate::missions::item_code;
    if !open(&r.code) {
        return false;
    }
    let station = match r.station.material {
        Some(m) => can_have(&item_code(Item::Block(m)), recipes, makes, open, memo),
        None if r.station.code == crate::station::RAIL_YARD => open(crate::rail::yard::PLAN_RECIPE),
        None => true,
    };
    station
        && r.inputs
            .iter()
            .all(|(i, _)| can_have(&item_code(*i), recipes, makes, open, memo))
}

/// Design 13: no mission asks for what only it, or a mission after it,
/// opens. For each mission of each tree, with every mission of its tree
/// that does not wait on it done (the starter tree done for the later
/// trees, and the town tree's first job for the infrastructure tree), every
/// craft and place it asks for can be made: by a recipe that is open, whose
/// inputs can be made or gathered, at a station that can be built.
#[test]
fn every_missions_own_asks_are_open_once_the_missions_before_it_are_done() {
    use crate::inventory::Item;
    use crate::missions::{Mode, Want, item_code};
    use std::collections::{BTreeMap, BTreeSet};
    for mode in [Mode::Explorer, Mode::Survival] {
        let trees = three_trees(mode);
        let book = shipped_book();
        let recipes: Vec<&crate::station::Recipe> = book
            .recipes
            .iter()
            .filter(|r| !r.survival || mode == Mode::Survival)
            .collect();
        let makes = |r: &crate::station::Recipe| -> Vec<String> {
            r.outputs
                .iter()
                .map(|(i, _)| item_code(*i))
                .chain(r.tools.iter().map(|(t, _)| item_code(Item::Tool(*t))))
                .collect()
        };
        let ancestors = |chain: &Chain, id: &str| -> BTreeSet<String> {
            let mut out = BTreeSet::new();
            let mut stack: Vec<String> = chain
                .get(id)
                .map(|m| m.needs.iter().chain(&m.after).cloned().collect())
                .unwrap_or_default();
            while let Some(n) = stack.pop() {
                if out.insert(n.clone())
                    && let Some(m) = chain.get(&n)
                {
                    stack.extend(m.needs.iter().chain(&m.after).cloned());
                }
            }
            out
        };
        let whole =
            |c: &Chain| -> BTreeSet<String> { c.missions.iter().map(|m| m.id.clone()).collect() };
        for (t, chain) in trees.iter().enumerate() {
            for m in chain.missions.iter().filter(|m| m.pending.is_none()) {
                let mut done: [BTreeSet<String>; 3] = Default::default();
                // Everything in its tree that does not wait on it: what a
                // player can have done without this mission or one after
                // it (another branch's mixer, say, for the furnace's cement).
                done[t] = chain
                    .missions
                    .iter()
                    .filter(|n| n.id != m.id && !ancestors(chain, &n.id).contains(&m.id))
                    .map(|n| n.id.clone())
                    .collect();
                if t >= 1 {
                    done[0] = whole(&trees[0]);
                }
                if t == 2 {
                    done[1] = ancestors(&trees[1], "first-job");
                    done[1].insert("first-job".into());
                }
                let progress: Vec<Progress> = done
                    .iter()
                    .map(|d| Progress {
                        done: d.clone(),
                        ..Progress::default()
                    })
                    .collect();
                let asked: Vec<(&Chain, &Progress)> = trees.iter().zip(progress.iter()).collect();
                let open = |code: &str| recipe_open_in(&asked, code, &[], false);
                let mut memo: BTreeMap<String, bool> = BTreeMap::new();
                for o in &m.objectives {
                    if !matches!(o.kind, Kind::Craft | Kind::Place) {
                        continue;
                    }
                    let Want::Names(names) = &o.want else {
                        continue;
                    };
                    let ok = names.iter().any(|n| match n.strip_prefix("recipe:") {
                        Some(code) => recipes
                            .iter()
                            .find(|r| r.code == code)
                            .is_none_or(|r| can_make(r, &recipes, &makes, &open, &mut memo)),
                        None => can_have(n, &recipes, &makes, &open, &mut memo),
                    });
                    assert!(
                        ok,
                        "{mode:?}: {} asks for {names:?}, not open by then",
                        m.id
                    );
                }
            }
        }
    }
}
