use super::*;

fn cfg() -> TreeConfig {
    TreeConfig::shipped()
}

fn pack(goods: &[(&str, u32)]) -> BTreeMap<String, u32> {
    goods.iter().map(|(g, n)| (g.to_string(), *n)).collect()
}

/// Build `id` from a stash full enough, bringing what it needs.
fn build(g: &mut Growth, c: &TreeConfig, id: &str, households: u32) -> Reward {
    let node = c.node(id).unwrap().clone();
    for (good, n) in &node.bill {
        *g.stash.entry(good.clone()).or_default() += n;
    }
    let mut p = pack(&[]);
    for (good, n) in &node.bring {
        *p.entry(good.clone()).or_default() += n;
    }
    g.take(c, id).unwrap();
    g.bring(c, id, &mut p).unwrap();
    for _ in 1..node.pieces {
        assert_eq!(g.place(c, id, &mut p, households, false).unwrap(), None);
    }
    g.place(c, id, &mut p, households, false).unwrap().unwrap()
}

#[test]
fn the_shipped_tree_reads_and_has_no_nails() {
    let c = cfg();
    assert_eq!(c.nodes.len(), 16);
    assert!(c.validate().is_ok());
    let mut bad = c.clone();
    bad.nodes[0].bring.push(("nails".into(), 4));
    bad.nodes[0].bring_from = 1;
    bad.prices.insert("nails".into(), 1);
    assert!(bad.validate().is_err());
    let mut loopy = c.clone();
    loopy.nodes[0].parents.push("row".into());
    assert!(loopy.validate().is_err(), "a parent after its child");
}

/// Task 14.4: a node short of people stays locked; a built parent opens
/// its child.
#[test]
fn a_node_short_of_people_stays_locked_and_a_built_parent_opens_its_child() {
    let c = cfg();
    let mut g = Growth::default();
    let opened = g.refresh(&c, 5, false);
    assert!(opened.contains(&"weaver".to_string()));
    assert!(opened.contains(&"well".to_string()));
    let stall = c.node("stall").unwrap();
    assert_eq!(g.state(stall), State::Locked);
    build(&mut g, &c, "well", 5);
    // The well is built but the stall needs 6 people and 40 trades.
    assert_eq!(g.state(stall), State::Locked);
    let reqs = g.requirements(stall, g.people(&c, 5), false);
    assert!(reqs.contains(&Req::People { need: 6, have: 5 }));
    g.traded = 40;
    let r = build(&mut g, &c, "weaver", 5);
    assert_eq!(r.people, 3);
    assert_eq!(r.coins, 30);
    assert_eq!(g.people(&c, 5), 8);
    // The weaver's people made 8: the stall opens with the weaver.
    assert_eq!(g.state(stall), State::Open);
    // The mill needs 10.
    assert_eq!(g.state(c.node("mill").unwrap()), State::Locked);
}

/// Design 14.2: the houses take the hamlet of 5 to 24, a town.
#[test]
fn houses_raise_the_population_and_the_stage_follows() {
    let c = cfg();
    let t = super::super::Tunables::shipped();
    let mut g = Growth::default();
    g.refresh(&c, 5, false);
    let at = |g: &Growth| stage_of(g.people(&c, 5), t.village_at, t.town_at);
    assert_eq!(at(&g), crate::town_growth::Stage::Hamlet);
    build(&mut g, &c, "weaver", 5);
    assert_eq!(at(&g), crate::town_growth::Stage::Village);
    g.jobs = 2;
    g.refresh(&c, 5, false);
    build(&mut g, &c, "potter", 5);
    g.delivered = 40;
    g.refresh(&c, 5, false);
    build(&mut g, &c, "farmhand", 5);
    assert_eq!(g.people(&c, 5), 17);
    build(&mut g, &c, "row", 5);
    assert_eq!(g.people(&c, 5), 24);
    assert_eq!(at(&g), crate::town_growth::Stage::Town);
}

/// Task 14.5: the stash pays first and the pack the rest; a piece waits
/// for what only the player brings.
#[test]
fn the_stash_pays_first_and_brought_items_gate_their_pieces() {
    let c = cfg();
    let mut g = Growth::default();
    g.refresh(&c, 5, false);
    g.take(&c, "well").unwrap();
    g.stash.insert("stone".into(), 4);
    let mut p = pack(&[("stone", 20)]);
    // Piece 0 costs 3 stone: all from the stash.
    g.place(&c, "well", &mut p, 5, false).unwrap();
    assert_eq!((g.stash["stone"], p["stone"]), (1, 20));
    // Piece 1: 1 from the stash, 2 from the pack.
    g.place(&c, "well", &mut p, 5, false).unwrap();
    assert_eq!((g.stash["stone"], p["stone"]), (0, 18));
    g.place(&c, "well", &mut p, 5, false).unwrap();
    assert_eq!(
        g.place(&c, "well", &mut p, 5, false),
        Err(Refused::NeedsBrought("rope".into(), 2))
    );
    p.insert("rope".into(), 2);
    assert_eq!(g.bring(&c, "well", &mut p), Ok(2));
    let r = g.place(&c, "well", &mut p, 5, false).unwrap().unwrap();
    assert_eq!(r.node, "well");
    assert!(g.built.contains("well"));
    assert_eq!(g.now, None);
    let mut empty = pack(&[]);
    g.take(&c, "weaver").unwrap();
    assert!(matches!(
        g.place(&c, "weaver", &mut empty, 5, false),
        Err(Refused::Short(_, _))
    ));
}

/// Design 14.7: a quarter of a building good sold and all of a delivery
/// go to the stash; a workshop gives each day, a share to the plot when
/// chosen.
#[test]
fn trade_deliveries_and_workshops_fill_the_stash() {
    let c = cfg();
    let mut g = Growth::default();
    g.traded_good(&c, "planks", 8);
    g.traded_good(&c, "wheat", 8);
    assert_eq!(g.traded, 16);
    g.traded = 16;
    assert_eq!(g.stash.get("planks"), Some(&2));
    // One at a time adds up: the fourth single sale gives one.
    for _ in 0..3 {
        g.traded_good(&c, "log", 1);
    }
    assert_eq!(g.stash.get("log"), Some(&0));
    g.traded_good(&c, "log", 1);
    assert_eq!(g.stash.get("log"), Some(&1));
    assert_eq!(g.stash.get("wheat"), None);
    g.delivered_good("stone", 10);
    assert_eq!((g.delivered, g.stash["stone"]), (10, 10));
    g.built.insert("mill".into());
    g.daily(&c, 10, 5, false);
    g.daily(&c, 12, 5, false);
    assert_eq!(g.stash["flour"], 8);
    g.to_plot = true;
    g.daily(&c, 13, 5, false);
    assert_eq!((g.stash["flour"], g.plot_chest["flour"]), (11, 1));
}

/// Design 14.10: the three coin options.
#[test]
fn coins_fill_the_stash_buy_what_you_bring_or_commission() {
    let c = cfg();
    let mut g = Growth::default();
    g.refresh(&c, 5, false);
    let node = c.node("well").unwrap().clone();
    let mut wallet = 1000;
    // 12 stone at 2, a quarter more: 30.
    assert_eq!(g.shortfall_cost(&c, &node), 30);
    assert_eq!(g.fill_stash(&c, "well", &mut wallet), Ok(30));
    assert_eq!(g.stash["stone"], 12);
    assert_eq!(
        g.fill_stash(&c, "well", &mut wallet),
        Err(Refused::NothingShort)
    );
    // Rope 2 at 4, doubled: 16.
    assert_eq!(g.buy_bring(&c, "well", &mut wallet), Ok(16));
    assert!(g.to_bring(&node).is_empty());
    assert_eq!(wallet, 1000 - 46);
    assert_eq!(g.purse, 46);
    assert_eq!(g.traded, 46 / 4);
    // Commission the weaver: the whole bill at double.
    let weaver = c.node("weaver").unwrap().clone();
    let cost = g.commission_cost(&c, &weaver);
    // The stash already holds 12 of its 16 stone.
    assert_eq!(cost, (4 * 2 + 16 * 3 + 8 * 3) * 2);
    let mut poor = 1;
    assert_eq!(
        g.commission(&c, "weaver", &mut poor, 4),
        Err(Refused::Coins(cost))
    );
    assert_eq!(g.commission(&c, "weaver", &mut wallet, 4), Ok(cost));
    assert!(g.daily(&c, 4, 5, false).is_empty());
    let done = g.daily(&c, 5, 5, false);
    assert_eq!(done[0].node, "weaver");
    assert!(g.built.contains("weaver"));
}

/// Design 14.9: a built node's service; a dock only on water.
#[test]
fn built_nodes_give_their_services_and_the_dock_wants_water() {
    let c = cfg();
    let mut g = Growth::default();
    g.built
        .extend(["well".into(), "weaver".into(), "smithy".into()]);
    assert_eq!(g.services(&c), vec![Service::Water, Service::Smithing]);
    assert!(g.has(&c, Service::Smithing));
    g.built.insert("stall".into());
    g.delivered = 60;
    g.refresh(&c, 14, false);
    assert!(!g.opened.contains("dock"));
    g.refresh(&c, 14, true);
    assert!(g.opened.contains("dock"));
}

/// Design 14.11: a record without the new fields reads as a fresh town.
#[test]
fn an_empty_record_reads_as_a_fresh_town() {
    let g: Growth = ron::from_str("()").unwrap();
    assert_eq!(g, Growth::default());
}

#[test]
fn a_world_site_maps_its_pieces_onto_the_nodes_and_its_last_finishes_it() {
    let c = cfg();
    let node = c.node("weaver").unwrap().clone();
    let mut g = Growth::default();
    g.refresh(&c, 5, false);
    g.take(&c, "weaver").unwrap();
    for (good, n) in &node.bill {
        g.stash.insert(good.clone(), *n);
    }
    let mut p = pack(&[]);
    // A site of 20 world pieces over the node's 8.
    let total = 20;
    let mut paid = None;
    for struck in 1..=total {
        let upto = pieces_for(&node, struck, total);
        paid = g.place_upto(&c, "weaver", upto, &mut p, 5, false).unwrap();
        if struck < total {
            assert!(paid.is_none(), "finished early at {struck}");
            assert!(upto < node.pieces);
        }
    }
    assert_eq!(paid.unwrap().node, "weaver");
    assert!(g.built.contains("weaver"));
    assert!(
        g.stash.values().all(|n| *n == 0),
        "the stash paid the whole bill"
    );
}

#[test]
fn a_record_without_sites_reads() {
    let g: Growth = ron::from_str("(built: [\"well\"])").unwrap();
    assert!(g.sites.is_empty());
    assert!(g.built.contains("well"));
}
