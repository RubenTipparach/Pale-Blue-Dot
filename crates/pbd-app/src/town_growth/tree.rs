//! The growth tree in the game (`town-growth` design 14): each town's
//! `town_growth` record read from the save, brought to today, and every
//! request the board makes of it (take, bring, place a piece, the coin
//! options, the workshop share) written through the save's durable path
//! with the purse and the pack in one line. The rules are
//! `pbd_core::town_growth::tree`'s, the same the server runs.
//!
//! The record is the player's (`Author::Player`): every change to it starts
//! with something the player did at the board or the trader, and the day's
//! workshop output and finished commissions are brought to today when the
//! player next touches it, so the world never proposes a line that the
//! player's would refuse.

use crate::economy::{Shop, TownInfo, Why, goodwill_of};
use crate::saves::WorldSave;
use pbd_core::economy::coins::Reason;
use pbd_core::economy::coins::{PURSE_ID, PURSE_KIND, PURSE_SCHEMA};
use pbd_core::economy::goodwill::{GOODWILL_KIND, GOODWILL_SCHEMA};
use pbd_core::inventory::Slots;
use pbd_core::records::{Author, Record};

use pbd_core::sites::SiteKind;
use pbd_core::town_growth::tree::{Growth, Refused, Reward, TREE_KIND, TREE_SCHEMA, TreeConfig};
use std::collections::BTreeMap;

/// `assets/config/town_growth_tree.ron`, read once and checked.
pub fn tree() -> &'static TreeConfig {
    static T: std::sync::OnceLock<TreeConfig> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let path = crate::config::config_dir().join("town_growth_tree.ron");
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        TreeConfig::parse(&text).unwrap_or_else(|e| panic!("{e}"))
    })
}

/// The town's households: its `town_life`'s people, 0 before it has one.
pub fn households(save: &WorldSave, site: u32) -> u32 {
    super::life_of(save, site).map_or(0, |l| l.people())
}

/// A harbour is on water (the dock's node).
pub fn on_water(kind: SiteKind) -> bool {
    kind == SiteKind::Harbour
}

/// The town's record as saved, or a fresh town's (an old save's town picks
/// the tree up here, at its own people).
pub fn stored(save: &WorldSave, site: u32) -> Growth {
    save.records
        .get(TREE_KIND, u64::from(site))
        .and_then(|r| r.read())
        .unwrap_or_default()
}

/// The record brought to `day`: workshops' output, commissions done and
/// every node whose requirements are met opened. The finished
/// commissions' rewards with it.
pub fn today(save: &WorldSave, site: u32, kind: SiteKind, day: u64) -> (Growth, Vec<Reward>) {
    let mut g = stored(save, site);
    let done = g.daily(tree(), day, households(save, site), on_water(kind));
    (g, done)
}

pub fn line(site: u32, g: &Growth) -> Record {
    Record::of(TREE_KIND, u64::from(site), TREE_SCHEMA, g)
}

/// The pack's count of every good the tree names; an item the game does
/// not make yet counts 0.
fn pack_counts(slots: &Slots, cfg: &TreeConfig) -> BTreeMap<String, u32> {
    cfg.prices
        .keys()
        .filter_map(|g| {
            let item = pbd_core::station::item_named(g)?;
            Some((g.clone(), slots.count(item)))
        })
        .collect()
}

/// `slots` with what `before` lost against `after` taken out.
fn take_spent(
    slots: &Slots,
    before: &BTreeMap<String, u32>,
    after: &BTreeMap<String, u32>,
) -> Option<Slots> {
    let spent: Vec<(String, u32)> = before
        .iter()
        .filter_map(|(g, n)| {
            let left = after.get(g).copied().unwrap_or(0);
            (left < *n).then(|| (g.clone(), n - left))
        })
        .collect();
    crate::construction::take_goods(slots, &spent).ok()
}

/// What a board request ended in.
#[derive(Debug, PartialEq, Eq)]
pub enum Done {
    Ok,
    /// The node's last piece: what it paid.
    Built(Reward),
}

/// A growth request at the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Take(String),
    Bring(String),
    /// The board's stopgap: the next piece struck from the board (debug
    /// builds only; the building is struck on its plot).
    Place(String),
    /// A piece of the node's site struck in the world: the node's pieces
    /// placed up to this many (design 14.5).
    Strike(String, u32),
    FillStash(String),
    BuyBring(String),
    Commission(String),
    /// Workshop output's share to the player's plot (`true`) or the stash.
    ToPlot(bool),
    /// Empty the plot chest into the pack.
    Collect,
}

impl Shop<'_> {
    fn day(&self) -> u64 {
        pbd_core::daylight::Clock {
            seconds: self.now_s,
        }
        .day()
    }

    /// Do `ask` for `town`'s growth: the record, the pack, the purse and the
    /// town's goodwill in one line.
    pub fn growth(&mut self, town: &TownInfo, ask: &Ask) -> Result<Done, Why> {
        if self.save.joined()
            && let Some(request) = self.growth_request(town, ask)?
        {
            self.save.send_request(request);
            return Ok(Done::Ok);
        }
        let cfg = tree();
        let day = self.day();
        let (mut g, mut rewards) = today(self.save, town.site, town.kind, day);
        let homes = households(self.save, town.site);
        let water = on_water(town.kind);
        let mut slots = self.slots.clone();
        let mut wallet = self.eco.purse.coins;
        let refused = |r: Refused| Why::Growth(GrowthWhy::of(&r));
        match ask {
            Ask::Take(id) => g.take(cfg, id).map_err(refused)?,
            Ask::Strike(id, upto) => {
                let before = pack_counts(&slots, cfg);
                let mut pack = before.clone();
                if let Some(r) = g
                    .place_upto(cfg, id, *upto, &mut pack, homes, water)
                    .map_err(refused)?
                {
                    rewards.push(r);
                }
                slots = take_spent(&slots, &before, &pack).ok_or(Why::Unsaved)?;
            }
            Ask::Bring(id) | Ask::Place(id) => {
                let before = pack_counts(&slots, cfg);
                let mut pack = before.clone();
                if matches!(ask, Ask::Bring(_)) {
                    g.bring(cfg, id, &mut pack).map_err(refused)?;
                } else if let Some(r) =
                    g.place(cfg, id, &mut pack, homes, water).map_err(refused)?
                {
                    rewards.push(r);
                }
                slots = take_spent(&slots, &before, &pack).ok_or(Why::Unsaved)?;
            }
            Ask::FillStash(id) => {
                g.fill_stash(cfg, id, &mut wallet).map_err(refused)?;
            }
            Ask::BuyBring(id) => {
                g.buy_bring(cfg, id, &mut wallet).map_err(refused)?;
            }
            Ask::Commission(id) => {
                g.commission(cfg, id, &mut wallet, day).map_err(refused)?;
            }
            Ask::ToPlot(on) => g.to_plot = *on,
            Ask::Collect => {
                let goods: Vec<(String, u32)> = std::mem::take(&mut g.plot_chest)
                    .into_iter()
                    .filter(|(_, n)| *n > 0)
                    .collect();
                slots = crate::construction::give_goods(&slots, &goods).ok_or(Why::Unsaved)?;
            }
        }
        let mut purse = self.eco.purse.clone();
        if wallet < purse.coins {
            purse
                .change(Reason::Bought, purse.coins - wallet)
                .map_err(|_| Why::Trade(pbd_core::economy::trade::Refused::Short))?;
        }
        let mut goodwill = goodwill_of(self.save, town.site);
        let mut stepped = false;
        for r in &rewards {
            purse
                .change(Reason::Mission, r.coins)
                .expect("an earning is never refused");
            stepped |= self.raise_goodwill(&mut goodwill, r.reputation.max(0) as u32);
        }
        let lines = vec![
            line(town.site, &g),
            Record::of(
                GOODWILL_KIND,
                u64::from(town.site),
                GOODWILL_SCHEMA,
                &goodwill,
            ),
        ];
        if self.save.store(&Author::Player(0), lines).is_none() {
            return Err(Why::Unsaved);
        }
        let purse_line = Record::of(PURSE_KIND, PURSE_ID, PURSE_SCHEMA, &purse);
        if !self.save.store_with_hands(purse_line, PURSE_SCHEMA, &slots) {
            return Err(Why::Unsaved);
        }
        self.save.note_record_kinds(&[
            (TREE_KIND, TREE_SCHEMA),
            (PURSE_KIND, PURSE_SCHEMA),
            (GOODWILL_KIND, GOODWILL_SCHEMA),
        ]);
        self.eco.purse = purse;
        *self.slots = slots;
        self.note_step(town, stepped);
        Ok(rewards.pop().map_or(Done::Ok, Done::Built))
    }
}

impl Shop<'_> {
    /// A joined player's growth request, sent to the server
    /// (`Request::Growth`, protocol 9): the coin options charged to the
    /// player's own purse here first. `None` for what stays local (taking
    /// the plot chest's goods into the pack).
    fn growth_request(
        &mut self,
        town: &TownInfo,
        ask: &Ask,
    ) -> Result<Option<pbd_core::net::protocol::Request>, Why> {
        use pbd_core::town_growth::tree::GrowthAct;
        let cfg = tree();
        let g = stored(self.save, town.site);
        let node_of = |id: &str| cfg.nodes.iter().position(|n| n.id == id);
        let (act, id, arg, cost) = match ask {
            Ask::Take(id) => (GrowthAct::Take, id.as_str(), 0, 0),
            Ask::Bring(id) => (GrowthAct::Bring, id.as_str(), 0, 0),
            Ask::Place(id) => (
                GrowthAct::Strike,
                id.as_str(),
                g.placed.get(id).copied().unwrap_or(0) + 1,
                0,
            ),
            Ask::Strike(id, upto) => (GrowthAct::Strike, id.as_str(), *upto, 0),
            Ask::FillStash(id) | Ask::BuyBring(id) | Ask::Commission(id) => {
                let Some(node) = cfg.node(id) else {
                    return Err(Why::Growth(GrowthWhy::of(&Refused::NoNode)));
                };
                let (act, cost) = match ask {
                    Ask::FillStash(_) => (GrowthAct::FillStash, g.shortfall_cost(cfg, node)),
                    Ask::BuyBring(_) => (GrowthAct::BuyBring, g.bring_cost(cfg, node)),
                    _ => (GrowthAct::Commission, g.commission_cost(cfg, node)),
                };
                (act, id.as_str(), 0, cost)
            }
            Ask::ToPlot(on) => (GrowthAct::ToPlot, "", u32::from(*on), 0),
            Ask::Collect => return Ok(None),
        };
        let node = if act == GrowthAct::ToPlot {
            0
        } else {
            node_of(id).ok_or(Why::Growth(GrowthWhy::of(&Refused::NoNode)))?
        };
        if cost > 0 {
            let mut purse = self.eco.purse.clone();
            purse
                .change(Reason::Bought, cost)
                .map_err(|_| Why::Growth(GrowthWhy::of(&Refused::Coins(cost))))?;
            let line = Record::of(PURSE_KIND, PURSE_ID, PURSE_SCHEMA, &purse);
            if !self.save.store_with_hands(line, PURSE_SCHEMA, self.slots) {
                return Err(Why::Unsaved);
            }
            self.eco.purse = purse;
        }
        Ok(Some(pbd_core::net::protocol::Request::Growth {
            town: town.site,
            node: node as u16,
            act: act.code() | if on_water(town.kind) { 0x80 } else { 0 },
            arg,
        }))
    }
}

/// The growth line a trade adds: a share of the building goods sold.
pub fn traded_line(save: &WorldSave, site: u32, sold: &[(String, u32)]) -> Option<Record> {
    if sold.is_empty() {
        return None;
    }
    let mut g = stored(save, site);
    for (code, n) in sold {
        g.traded_good(tree(), code, *n);
    }
    Some(line(site, &g))
}

/// The growth line a handed-in job adds: one job, and a gathering job's
/// goods delivered into the stash.
pub fn handed_in_line(save: &WorldSave, job: &pbd_core::economy::jobs::Job) -> Record {
    use pbd_core::economy::jobs::JobKind;
    let mut g = stored(save, job.site);
    g.job_done();
    if matches!(job.kind, JobKind::Gather | JobKind::Deliver) {
        let n: u32 = job.objectives.iter().map(|o| o.count).sum();
        if job.kind == JobKind::Gather && !job.thing.is_empty() {
            g.delivered_good(&job.thing, n);
        } else {
            g.delivered += n;
        }
    }
    line(job.site, &g)
}

/// A refused growth request as the board keeps it: `Copy`, its good
/// named by its place in the tree's price list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrowthWhy {
    pub kind: u8,
    pub good: u16,
    pub count: u64,
}

impl GrowthWhy {
    pub fn of(r: &Refused) -> Self {
        let good = |g: &str| tree().prices.keys().position(|k| k == g).unwrap_or(0) as u16;
        let (kind, good, count) = match r {
            Refused::NoNode => (0, 0, 0),
            Refused::NotOpen => (1, 0, 0),
            Refused::Built => (2, 0, 0),
            Refused::NeedsBrought(g, n) => (3, good(g), u64::from(*n)),
            Refused::Short(g, n) => (4, good(g), u64::from(*n)),
            Refused::NothingShort => (5, 0, 0),
            Refused::Coins(c) => (6, 0, *c),
        };
        Self { kind, good, count }
    }

    pub fn refused(self) -> Refused {
        let good = || {
            tree()
                .prices
                .keys()
                .nth(usize::from(self.good))
                .cloned()
                .unwrap_or_default()
        };
        match self.kind {
            0 => Refused::NoNode,
            1 => Refused::NotOpen,
            2 => Refused::Built,
            3 => Refused::NeedsBrought(good(), self.count as u32),
            4 => Refused::Short(good(), self.count as u32),
            5 => Refused::NothingShort,
            _ => Refused::Coins(self.count),
        }
    }
}

/// The words for a refused growth request.
pub fn refused_words(r: &Refused) -> pbd_core::locale::Localized {
    use pbd_core::locale::{tr, tr_with};
    match r {
        Refused::NoNode | Refused::NotOpen => tr("town_growth.refused.locked"),
        Refused::Built => tr("town_growth.refused.built"),
        Refused::NeedsBrought(g, n) => tr_with(
            "town_growth.refused.bring",
            &[("count", n), ("good", &crate::construction::good_name(g))],
        ),
        Refused::Short(g, n) => tr_with(
            "town_growth.refused.short",
            &[("count", n), ("good", &crate::construction::good_name(g))],
        ),
        Refused::NothingShort => tr("town_growth.refused.nothing"),
        Refused::Coins(c) => tr_with("town_growth.refused.coins", &[("coins", c)]),
    }
}

/// One row of the growth section on the town board (design 14.4).
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Heading(pbd_core::locale::Localized),
    Line(pbd_core::locale::Localized),
    /// A line with its button.
    Button(
        pbd_core::locale::Localized,
        Ask,
        pbd_core::locale::Localized,
    ),
}

/// A node's name.
pub fn node_name(id: &str) -> pbd_core::locale::Localized {
    pbd_core::locale::tr(&format!("town_growth.node.{id}"))
}

fn service_name(s: pbd_core::town_growth::tree::Service) -> pbd_core::locale::Localized {
    pbd_core::locale::tr(&format!("town_growth.service.{s:?}").to_lowercase())
}

fn goods_list(goods: &BTreeMap<String, u32>) -> String {
    goods
        .iter()
        .filter(|(_, n)| **n > 0)
        .map(|(g, n)| format!("{n} {}", crate::construction::good_name(g)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The growth tree's rows for `site` on `day`: the people and the stage,
/// the stash, every node with its state, the node in hand's assemble rows
/// and coin options, what the built ones give, and the workshops' share.
pub fn board_rows(save: &WorldSave, site: u32, kind: SiteKind, day: u64) -> Vec<Row> {
    use pbd_core::locale::{tr, tr_with};
    let cfg = tree();
    let (g, _) = today(save, site, kind, day);
    let homes = households(save, site);
    let people = g.people(cfg, homes);
    let mut rows = vec![Row::Heading(tr("town_growth.tree.title"))];
    let stash = goods_list(&g.stash);
    rows.push(Row::Line(if stash.is_empty() {
        tr("town_growth.stash.empty")
    } else {
        tr_with("town_growth.stash.line", &[("goods", &stash)])
    }));
    for node in &cfg.nodes {
        rows.extend(node_block(&g, node, people, kind));
    }
    if cfg
        .nodes
        .iter()
        .any(|n| g.built.contains(&n.id) && !n.daily.is_empty())
    {
        rows.push(Row::Button(
            tr(if g.to_plot {
                "town_growth.share.plot"
            } else {
                "town_growth.share.stash"
            }),
            Ask::ToPlot(!g.to_plot),
            tr("town_growth.share.switch"),
        ));
    }
    let chest = goods_list(&g.plot_chest);
    if !chest.is_empty() {
        rows.push(Row::Button(
            tr_with("town_growth.share.waiting", &[("goods", &chest)]),
            Ask::Collect,
            tr("town_growth.share.collect"),
        ));
    }
    rows
}

/// The rows of one node: its state line, and while in hand its assemble
/// rows and coin options.
fn node_block(
    g: &Growth,
    node: &pbd_core::town_growth::tree::Node,
    people: u32,
    kind: SiteKind,
) -> Vec<Row> {
    use pbd_core::locale::{tr, tr_with};
    use pbd_core::town_growth::tree::{Req, State};
    let cfg = tree();
    let mut rows = Vec::new();
    let name = node_name(&node.id);
    match g.state(node) {
        State::Done => rows.push(Row::Line(tr_with(
            "town_growth.tree.done",
            &[("name", &name), ("gives", &service_name(node.service))],
        ))),
        State::Open => rows.push(Row::Button(
            tr_with("town_growth.tree.open", &[("name", &name)]),
            Ask::Take(node.id.clone()),
            tr("town_growth.tree.assemble"),
        )),
        State::Locked => {
            let reqs = g.requirements(node, people, on_water(kind));
            let Some(first) = reqs.iter().find(|r| !r.met()) else {
                return rows;
            };
            let why = match first {
                Req::Parent(p, _) => tr_with("town_growth.req.parent", &[("name", &node_name(p))]),
                Req::People { need, have } => {
                    tr_with("town_growth.req.people", &[("need", need), ("have", have)])
                }
                Req::Goal { kind, need, have } => tr_with(
                    match kind {
                        pbd_core::town_growth::tree::GoalKind::Trade => "town_growth.req.trade",
                        pbd_core::town_growth::tree::GoalKind::Jobs => "town_growth.req.jobs",
                        pbd_core::town_growth::tree::GoalKind::Deliver => "town_growth.req.deliver",
                    },
                    &[("need", need), ("have", have)],
                ),
                Req::Water(_) => tr("town_growth.req.water"),
            };
            rows.push(Row::Line(tr_with(
                "town_growth.tree.locked",
                &[("name", &name), ("why", &why)],
            )));
        }
        State::Now => {
            let placed = g.placed.get(&node.id).copied().unwrap_or(0);
            if g.commissioned.contains_key(&node.id) {
                rows.push(Row::Line(tr_with(
                    "town_growth.tree.commissioned",
                    &[("name", &name)],
                )));
                return rows;
            }
            let now = tr_with(
                "town_growth.tree.now",
                &[
                    ("name", &name),
                    ("placed", &placed),
                    ("pieces", &node.pieces),
                ],
            );
            // The building is struck on its plot; the board's PLACE
            // is a debug build's stopgap.
            rows.push(if cfg!(debug_assertions) {
                Row::Button(
                    now,
                    Ask::Place(node.id.clone()),
                    tr("town_growth.tree.place"),
                )
            } else {
                Row::Line(now)
            });
            let bring: BTreeMap<String, u32> = g.to_bring(node).into_iter().collect();
            if !bring.is_empty() {
                let goods = goods_list(&bring);
                rows.push(Row::Button(
                    tr_with("town_growth.bring.line", &[("goods", &goods)]),
                    Ask::Bring(node.id.clone()),
                    tr("town_growth.bring.hand_over"),
                ));
                rows.push(Row::Button(
                    tr_with("town_growth.coins.buy", &[("goods", &goods)]),
                    Ask::BuyBring(node.id.clone()),
                    tr_with(
                        "town_growth.coins.pay",
                        &[("coins", &g.bring_cost(cfg, node))],
                    ),
                ));
            }
            let short = g.shortfall(node);
            if !short.is_empty() {
                rows.push(Row::Button(
                    tr_with("town_growth.coins.fill", &[("goods", &goods_list(&short))]),
                    Ask::FillStash(node.id.clone()),
                    tr_with(
                        "town_growth.coins.pay",
                        &[("coins", &g.shortfall_cost(cfg, node))],
                    ),
                ));
            }
            rows.push(Row::Button(
                tr("town_growth.coins.commission"),
                Ask::Commission(node.id.clone()),
                tr_with(
                    "town_growth.coins.pay",
                    &[("coins", &g.commission_cost(cfg, node).max(1))],
                ),
            ));
        }
    }
    rows
}

/// One node's rows for the tree's side card.
pub fn node_rows(save: &WorldSave, site: u32, kind: SiteKind, day: u64, id: &str) -> Vec<Row> {
    let cfg = tree();
    let (g, _) = today(save, site, kind, day);
    let people = g.people(cfg, households(save, site));
    cfg.node(id)
        .map_or_else(Vec::new, |n| node_block(&g, n, people, kind))
}

/// The town's population: its households and its built houses (design
/// 14.2).
pub fn population(save: &WorldSave, site: u32) -> u32 {
    stored(save, site).people(tree(), households(save, site))
}

/// Each node's place on the card tree (design 14.4, M33's layout): its
/// column one right of its deepest parent, its row the next free one in
/// that column, in the config's order. Indexed as `cfg.nodes`.
pub fn tree_layout(cfg: &TreeConfig) -> Vec<(usize, usize)> {
    let mut at: Vec<(usize, usize)> = Vec::with_capacity(cfg.nodes.len());
    let mut rows: BTreeMap<usize, usize> = BTreeMap::new();
    for node in &cfg.nodes {
        let col = node
            .parents
            .iter()
            .filter_map(|p| cfg.nodes.iter().position(|n| &n.id == p))
            .filter_map(|i| at.get(i))
            .map(|(c, _)| c + 1)
            .max()
            .unwrap_or(0);
        let row = rows.entry(col).or_default();
        at.push((col, *row));
        *row += 1;
    }
    at
}

/// One card of the tree: the node's state, its first unmet requirement
/// ("Needs 12 people (8 now)"), and what it gives.
#[derive(Clone, Debug, PartialEq)]
pub struct CardView {
    pub id: String,
    pub state: pbd_core::town_growth::tree::State,
    pub name: pbd_core::locale::Localized,
    pub need: Option<pbd_core::locale::Localized>,
    pub gives: pbd_core::locale::Localized,
    /// Placed and all, for a node in hand.
    pub placed: (u32, u32),
}

/// The words of a requirement.
pub fn req_words(r: &pbd_core::town_growth::tree::Req) -> pbd_core::locale::Localized {
    use pbd_core::locale::{tr, tr_with};
    use pbd_core::town_growth::tree::{GoalKind, Req};
    match r {
        Req::Parent(p, _) => tr_with("town_growth.req.parent", &[("name", &node_name(p))]),
        Req::People { need, have } => {
            tr_with("town_growth.req.people", &[("need", need), ("have", have)])
        }
        Req::Goal { kind, need, have } => tr_with(
            match kind {
                GoalKind::Trade => "town_growth.req.trade",
                GoalKind::Jobs => "town_growth.req.jobs",
                GoalKind::Deliver => "town_growth.req.deliver",
            },
            &[("need", need), ("have", have)],
        ),
        Req::Water(_) => tr("town_growth.req.water"),
    }
}

/// The town's cards, in `cfg.nodes`' order. A dock away from water is
/// left out (its card is never shown).
pub fn cards(save: &WorldSave, site: u32, kind: SiteKind, day: u64) -> Vec<Option<CardView>> {
    let cfg = tree();
    let (g, _) = today(save, site, kind, day);
    let people = g.people(cfg, households(save, site));
    let water = on_water(kind);
    cfg.nodes
        .iter()
        .map(|node| {
            if node.on_water && !water {
                return None;
            }
            let state = g.state(node);
            let need = (state == pbd_core::town_growth::tree::State::Locked)
                .then(|| {
                    g.requirements(node, people, water)
                        .iter()
                        .find(|r| !r.met())
                        .map(req_words)
                })
                .flatten();
            Some(CardView {
                id: node.id.clone(),
                state,
                name: node_name(&node.id),
                need,
                gives: service_name(node.service),
                placed: (g.placed.get(&node.id).copied().unwrap_or(0), node.pieces),
            })
        })
        .collect()
}

/// Whether `site`'s town has built the node that gives `service` (design
/// 14.9): what the game's systems read.
pub fn has_service(
    save: &WorldSave,
    site: u32,
    service: pbd_core::town_growth::tree::Service,
) -> bool {
    save.records.get(TREE_KIND, u64::from(site)).is_some()
        && stored(save, site).has(tree(), service)
}
