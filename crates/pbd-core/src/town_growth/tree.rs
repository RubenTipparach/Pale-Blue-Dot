//! The growth tree (`town-growth` design 14): a town grows through a tree
//! of buildings. Each node opens on its parents, its population and its
//! goal; an open node is an Assemble job paid from the town stash first and
//! the pack after; a built house raises the population. Every number is in
//! `assets/config/town_growth_tree.ron`.
//!
//! One rule for single player and the server: every function here is pure
//! over [`TreeConfig`] and a town's [`Growth`] record. Growth gates nothing
//! else (design 14.8).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The record's kind and schema; its id is the town's site id.
pub const TREE_KIND: &str = "town_growth";
pub const TREE_SCHEMA: u32 = 1;

/// A share as `num` in `den`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Share(pub u32, pub u32);

impl Share {
    fn of(self, n: u32) -> u32 {
        n * self.0 / self.1.max(1)
    }
}

/// What a node's goal counts (design 14.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum GoalKind {
    Trade,
    Jobs,
    Deliver,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub kind: GoalKind,
    pub count: u32,
}

/// What a built node gives the player (design 14.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub enum Service {
    /// A household: no service, its people.
    Home,
    /// Water drawn free.
    Water,
    /// The trader's second shelf.
    Shelf,
    /// Tools made and mended for coins.
    Smithing,
    Leather,
    /// Safe nights.
    Wall,
    /// A horse to buy, carts mended.
    Horses,
    Flour,
    Bread,
    /// A bed that skips the night, hot meals.
    Inn,
    /// A bell at dusk.
    Bell,
    /// A second board job a day.
    School,
    /// Fishing boats to hire.
    Boats,
}

/// One building of the tree.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    #[serde(default)]
    pub parents: Vec<String>,
    /// The least people the town must have.
    #[serde(default)]
    pub people: u32,
    #[serde(default)]
    pub goal: Option<Goal>,
    pub coins: u64,
    /// Goodwill paid on the last piece.
    pub reputation: i32,
    /// People its houses add once built.
    #[serde(default)]
    pub adds_people: u32,
    /// The building-planner preset set out on its plot.
    pub preset: String,
    pub service: Service,
    /// Pieces of the site, struck one at a time.
    pub pieces: u32,
    /// The whole bill in stash goods, spread over the pieces.
    pub bill: Vec<(String, u32)>,
    /// What only the player brings, all of it before piece `bring_from`.
    #[serde(default)]
    pub bring: Vec<(String, u32)>,
    #[serde(default)]
    pub bring_from: u32,
    /// Goods a day into the stash (or the player's plot) once built.
    #[serde(default)]
    pub daily: Vec<(String, u32)>,
    /// Only in a town on water.
    #[serde(default)]
    pub on_water: bool,
}

/// `assets/config/town_growth_tree.ron`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TreeConfig {
    /// The goods the stash holds.
    pub stash_goods: Vec<String>,
    /// Coins a good costs, for every good a bill or a bring names.
    pub prices: BTreeMap<String, u32>,
    /// The share of a building good the player sells that goes to the stash.
    pub trade_share: Share,
    /// The share of a workshop's output that goes to the player's plot
    /// when chosen.
    pub plot_share: Share,
    /// A plain job's goodwill.
    pub job_reputation: i32,
    /// Pay into the stash: the price times this.
    pub stash_markup: Share,
    /// Buy what you bring: the price times this.
    pub bring_markup: u32,
    /// Commission: the rest at the price times this, done in these days.
    pub commission_markup: u32,
    pub commission_days: u64,
    /// Coins paid into the purse that count as one trade for the goals.
    pub coins_per_trade: u32,
    pub nodes: Vec<Node>,
}

impl TreeConfig {
    pub fn parse(text: &str) -> Result<Self, String> {
        let t: TreeConfig =
            ron::from_str(text).map_err(|e| format!("town_growth_tree.ron: {e}"))?;
        t.validate()?;
        Ok(t)
    }

    pub fn shipped() -> Self {
        Self::parse(include_str!(
            "../../../../assets/config/town_growth_tree.ron"
        ))
        .expect("the shipped town_growth_tree.ron")
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.trade_share.1 == 0 || self.plot_share.1 == 0 || self.stash_markup.1 == 0 {
            return Err("town_growth_tree: a share over 0".into());
        }
        if self.coins_per_trade == 0 || self.bring_markup == 0 || self.commission_markup == 0 {
            return Err("town_growth_tree: markups and coins_per_trade above 0".into());
        }
        let mut seen = BTreeSet::new();
        for n in &self.nodes {
            for p in &n.parents {
                // Parents come first, so the tree has no loop.
                if !seen.contains(p.as_str()) {
                    return Err(format!(
                        "town_growth_tree: {} parent {p} not before it",
                        n.id
                    ));
                }
            }
            if !seen.insert(n.id.as_str()) {
                return Err(format!("town_growth_tree: {} twice", n.id));
            }
            if n.pieces == 0 || (!n.bring.is_empty() && n.bring_from >= n.pieces) {
                return Err(format!("town_growth_tree: {} pieces and bring_from", n.id));
            }
            for (g, _) in &n.bill {
                if !self.stash_goods.contains(g) {
                    return Err(format!(
                        "town_growth_tree: {} {g} is not a stash good",
                        n.id
                    ));
                }
            }
            for (g, _) in n.bill.iter().chain(&n.bring) {
                if !self.prices.contains_key(g) {
                    return Err(format!("town_growth_tree: {} no price for {g}", n.id));
                }
            }
            for (g, _) in n.bring.iter().chain(&n.bill).chain(&n.daily) {
                if g.contains("nail") {
                    return Err(format!("town_growth_tree: {} no nails (G26)", n.id));
                }
            }
        }
        Ok(())
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}

/// `town_growth`: one town's growth (design 14.11). Absent from an old
/// save: [`Growth::default`] is the world's hamlet with nothing built.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Growth {
    pub built: BTreeSet<String>,
    /// Opened once; nothing closes again.
    pub opened: BTreeSet<String>,
    /// The open node whose job is in hand.
    pub now: Option<String>,
    pub traded: u32,
    pub jobs: u32,
    pub delivered: u32,
    pub stash: BTreeMap<String, u32>,
    /// Pieces placed, by node.
    pub placed: BTreeMap<String, u32>,
    /// What only the player brings, handed over, by node.
    pub brought: BTreeMap<String, BTreeMap<String, u32>>,
    /// A commissioned node and the day it is done.
    pub commissioned: BTreeMap<String, u64>,
    /// Workshop output's share goes to the player's plot chest.
    pub to_plot: bool,
    /// Waiting for the player at their plot.
    pub plot_chest: BTreeMap<String, u32>,
    /// Coins the town has been paid.
    pub purse: u64,
    /// The last day the workshops gave.
    pub day: u64,
    /// Building goods sold so far, by good: the stash's share is taken of
    /// the running total, so single sales add up.
    pub sold: BTreeMap<String, u32>,
    /// The construction site set out for a node on its plot (design 14.5),
    /// by node. Absent from a record written before sites, which reads as
    /// none set out: the game sets them out again.
    pub sites: BTreeMap<String, GrowthSite>,
}

/// A node's construction site: the `building-site` record and the plot
/// cell it was set out on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct GrowthSite {
    pub site: u64,
    pub cell: u32,
}

/// A node's state on the tree (design 14.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Done,
    Now,
    Open,
    Locked,
}

/// One requirement of a node, met or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Req {
    Parent(String, bool),
    People {
        need: u32,
        have: u32,
    },
    Goal {
        kind: GoalKind,
        need: u32,
        have: u32,
    },
    Water(bool),
}

impl Req {
    pub fn met(&self) -> bool {
        match self {
            Req::Parent(_, ok) | Req::Water(ok) => *ok,
            Req::People { need, have } | Req::Goal { need, have, .. } => have >= need,
        }
    }
}

/// What a finished node pays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reward {
    pub node: String,
    pub coins: u64,
    pub reputation: i32,
    pub people: u32,
}

/// Why a request is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    NoNode,
    NotOpen,
    Built,
    /// A piece waits for what the player brings.
    NeedsBrought(String, u32),
    /// Neither the stash nor the pack has enough.
    Short(String, u32),
    NothingShort,
    Coins(u64),
}

impl Growth {
    /// The town's population: its households and the built houses.
    pub fn people(&self, cfg: &TreeConfig, households: u32) -> u32 {
        households
            + cfg
                .nodes
                .iter()
                .filter(|n| self.built.contains(&n.id))
                .map(|n| n.adds_people)
                .sum::<u32>()
    }

    fn count(&self, kind: GoalKind) -> u32 {
        match kind {
            GoalKind::Trade => self.traded,
            GoalKind::Jobs => self.jobs,
            GoalKind::Deliver => self.delivered,
        }
    }

    pub fn requirements(&self, node: &Node, people: u32, on_water: bool) -> Vec<Req> {
        let mut r: Vec<Req> = node
            .parents
            .iter()
            .map(|p| Req::Parent(p.clone(), self.built.contains(p)))
            .collect();
        if node.people > 0 {
            r.push(Req::People {
                need: node.people,
                have: people,
            });
        }
        if let Some(g) = node.goal {
            r.push(Req::Goal {
                kind: g.kind,
                need: g.count,
                have: self.count(g.kind),
            });
        }
        if node.on_water {
            r.push(Req::Water(on_water));
        }
        r
    }

    pub fn state(&self, node: &Node) -> State {
        if self.built.contains(&node.id) {
            State::Done
        } else if !self.opened.contains(&node.id) {
            State::Locked
        } else if self.now.as_deref() == Some(node.id.as_str()) {
            State::Now
        } else {
            State::Open
        }
    }

    /// Open every node whose requirements are met; the newly opened, in
    /// the tree's order. Nothing closes.
    pub fn refresh(&mut self, cfg: &TreeConfig, households: u32, on_water: bool) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            let people = self.people(cfg, households);
            let next = cfg.nodes.iter().find(|n| {
                !self.opened.contains(&n.id)
                    && !self.built.contains(&n.id)
                    && self.requirements(n, people, on_water).iter().all(Req::met)
            });
            let Some(n) = next else { return out };
            self.opened.insert(n.id.clone());
            out.push(n.id.clone());
        }
    }

    /// Take an open node's Assemble job.
    pub fn take(&mut self, cfg: &TreeConfig, id: &str) -> Result<(), Refused> {
        let node = cfg.node(id).ok_or(Refused::NoNode)?;
        match self.state(node) {
            State::Done => Err(Refused::Built),
            State::Locked => Err(Refused::NotOpen),
            _ => {
                self.now = Some(id.to_string());
                Ok(())
            }
        }
    }

    /// What still has to be brought before the waiting pieces.
    pub fn to_bring(&self, node: &Node) -> Vec<(String, u32)> {
        let have = self.brought.get(&node.id);
        node.bring
            .iter()
            .filter_map(|(g, n)| {
                let h = have.and_then(|b| b.get(g)).copied().unwrap_or(0);
                (h < *n).then(|| (g.clone(), n - h))
            })
            .collect()
    }

    /// Hand over what the pack holds of the node's "you bring" items.
    pub fn bring(
        &mut self,
        cfg: &TreeConfig,
        id: &str,
        pack: &mut BTreeMap<String, u32>,
    ) -> Result<u32, Refused> {
        let node = cfg.node(id).ok_or(Refused::NoNode)?;
        if self.state(node) == State::Locked {
            return Err(Refused::NotOpen);
        }
        let mut moved = 0;
        for (g, n) in self.to_bring(node) {
            let have = pack.get(&g).copied().unwrap_or(0);
            let k = have.min(n);
            if k > 0 {
                *pack.entry(g.clone()).or_default() -= k;
                *self
                    .brought
                    .entry(id.into())
                    .or_default()
                    .entry(g)
                    .or_default() += k;
                moved += k;
            }
        }
        Ok(moved)
    }

    /// Place the next piece: its goods from the stash first, then the
    /// pack. The last piece pays the node and opens its children.
    pub fn place(
        &mut self,
        cfg: &TreeConfig,
        id: &str,
        pack: &mut BTreeMap<String, u32>,
        households: u32,
        on_water: bool,
    ) -> Result<Option<Reward>, Refused> {
        let node = cfg.node(id).ok_or(Refused::NoNode)?;
        match self.state(node) {
            State::Done => return Err(Refused::Built),
            State::Locked => return Err(Refused::NotOpen),
            _ => {}
        }
        let k = self.placed.get(id).copied().unwrap_or(0);
        if k >= node.bring_from
            && let Some((g, n)) = self.to_bring(node).into_iter().next()
        {
            return Err(Refused::NeedsBrought(g, n));
        }
        let cost = piece_cost(node, k);
        for (g, n) in &cost {
            let have = self.stash.get(g).copied().unwrap_or(0) + pack.get(g).copied().unwrap_or(0);
            if have < *n {
                return Err(Refused::Short(g.clone(), n - have));
            }
        }
        for (g, n) in cost {
            let s = self.stash.entry(g.clone()).or_default();
            let from_stash = (*s).min(n);
            *s -= from_stash;
            if n > from_stash {
                *pack.entry(g).or_default() -= n - from_stash;
            }
        }
        self.placed.insert(id.into(), k + 1);
        if k + 1 < node.pieces {
            return Ok(None);
        }
        Ok(Some(self.finish(cfg, node, households, on_water)))
    }

    /// Strike pieces until `upto` of the node's are placed (the site in the
    /// world maps its own pieces onto the node's, design 14.5): each paid
    /// as [`Growth::place`] pays it. The reward when the last is placed.
    pub fn place_upto(
        &mut self,
        cfg: &TreeConfig,
        id: &str,
        upto: u32,
        pack: &mut BTreeMap<String, u32>,
        households: u32,
        on_water: bool,
    ) -> Result<Option<Reward>, Refused> {
        let node = cfg.node(id).ok_or(Refused::NoNode)?;
        let upto = upto.min(node.pieces);
        let mut reward = None;
        while self.placed.get(id).copied().unwrap_or(0) < upto && !self.built.contains(id) {
            reward = self.place(cfg, id, pack, households, on_water)?;
        }
        Ok(reward)
    }

    fn finish(&mut self, cfg: &TreeConfig, node: &Node, households: u32, on_water: bool) -> Reward {
        self.built.insert(node.id.clone());
        self.opened.insert(node.id.clone());
        self.commissioned.remove(&node.id);
        if self.now.as_deref() == Some(node.id.as_str()) {
            self.now = None;
        }
        self.refresh(cfg, households, on_water);
        Reward {
            node: node.id.clone(),
            coins: node.coins,
            reputation: node.reputation,
            people: node.adds_people,
        }
    }

    /// The goods the remaining pieces still need from the stash.
    pub fn remaining_bill(&self, node: &Node) -> BTreeMap<String, u32> {
        let k = self.placed.get(&node.id).copied().unwrap_or(0);
        let mut out = BTreeMap::new();
        for p in k..node.pieces {
            for (g, n) in piece_cost(node, p) {
                *out.entry(g).or_default() += n;
            }
        }
        out
    }

    /// The stash's shortfall for the rest of the node.
    pub fn shortfall(&self, node: &Node) -> BTreeMap<String, u32> {
        self.remaining_bill(node)
            .into_iter()
            .filter_map(|(g, n)| {
                let h = self.stash.get(&g).copied().unwrap_or(0);
                (n > h).then_some((g, n - h))
            })
            .collect()
    }

    /// Coins to fill the stash's shortfall (design 14.10).
    pub fn shortfall_cost(&self, cfg: &TreeConfig, node: &Node) -> u64 {
        self.shortfall(node)
            .iter()
            .map(|(g, n)| marked(price(cfg, g) * n, cfg.stash_markup))
            .sum()
    }

    /// Coins to buy what is still to be brought, at the bring markup.
    pub fn bring_cost(&self, cfg: &TreeConfig, node: &Node) -> u64 {
        self.to_bring(node)
            .iter()
            .map(|(g, n)| u64::from(price(cfg, g) * n * cfg.bring_markup))
            .sum()
    }

    /// Coins to commission the rest: the bill not in the stash and the
    /// items not brought, at the commission markup.
    pub fn commission_cost(&self, cfg: &TreeConfig, node: &Node) -> u64 {
        let goods: u64 = self
            .shortfall(node)
            .into_iter()
            .chain(self.to_bring(node))
            .map(|(g, n)| u64::from(price(cfg, &g) * n))
            .sum();
        goods * u64::from(cfg.commission_markup)
    }

    fn pay(&mut self, cfg: &TreeConfig, wallet: &mut u64, cost: u64) -> Result<(), Refused> {
        if cost == 0 {
            return Err(Refused::NothingShort);
        }
        if *wallet < cost {
            return Err(Refused::Coins(cost));
        }
        *wallet -= cost;
        self.purse += cost;
        self.traded += (cost / u64::from(cfg.coins_per_trade)) as u32;
        Ok(())
    }

    /// Pay into the stash what the rest of the node lacks.
    pub fn fill_stash(
        &mut self,
        cfg: &TreeConfig,
        id: &str,
        wallet: &mut u64,
    ) -> Result<u64, Refused> {
        let node = self.open_node(cfg, id)?;
        let cost = self.shortfall_cost(cfg, node);
        let short = self.shortfall(node);
        self.pay(cfg, wallet, cost)?;
        for (g, n) in short {
            *self.stash.entry(g).or_default() += n;
        }
        Ok(cost)
    }

    /// Buy what you bring from the town.
    pub fn buy_bring(
        &mut self,
        cfg: &TreeConfig,
        id: &str,
        wallet: &mut u64,
    ) -> Result<u64, Refused> {
        let node = self.open_node(cfg, id)?;
        let cost = self.bring_cost(cfg, node);
        let short = self.to_bring(node);
        self.pay(cfg, wallet, cost)?;
        for (g, n) in short {
            *self
                .brought
                .entry(id.into())
                .or_default()
                .entry(g)
                .or_default() += n;
        }
        Ok(cost)
    }

    /// Commission the rest: the town's builders finish it by `day +
    /// commission_days` ([`Growth::daily`] hands it in).
    pub fn commission(
        &mut self,
        cfg: &TreeConfig,
        id: &str,
        wallet: &mut u64,
        day: u64,
    ) -> Result<u64, Refused> {
        let node = self.open_node(cfg, id)?;
        let cost = self.commission_cost(cfg, node).max(1);
        self.pay(cfg, wallet, cost)?;
        self.commissioned
            .insert(id.into(), day + cfg.commission_days);
        Ok(cost)
    }

    fn open_node<'a>(&self, cfg: &'a TreeConfig, id: &str) -> Result<&'a Node, Refused> {
        let node = cfg.node(id).ok_or(Refused::NoNode)?;
        match self.state(node) {
            State::Done => Err(Refused::Built),
            State::Locked => Err(Refused::NotOpen),
            _ if self.commissioned.contains_key(id) => Err(Refused::NothingShort),
            _ => Ok(node),
        }
    }

    /// The player sold `n` of `good` to the town's trader.
    pub fn traded_good(&mut self, cfg: &TreeConfig, good: &str, n: u32) {
        self.traded += n;
        if cfg.stash_goods.iter().any(|g| g == good) {
            let total = self.sold.entry(good.into()).or_default();
            let before = cfg.trade_share.of(*total);
            *total += n;
            let share = cfg.trade_share.of(*total) - before;
            *self.stash.entry(good.into()).or_default() += share;
        }
    }

    /// A delivery handed in: all of it into the stash.
    pub fn delivered_good(&mut self, good: &str, n: u32) {
        self.delivered += n;
        *self.stash.entry(good.into()).or_default() += n;
    }

    /// A plain board job handed in.
    pub fn job_done(&mut self) {
        self.jobs += 1;
    }

    /// Step to `day`: each day missed, each built workshop's output goes to
    /// the stash (a share to the plot chest when chosen), and commissions
    /// due are finished. Returns the rewards of those finished.
    pub fn daily(
        &mut self,
        cfg: &TreeConfig,
        day: u64,
        households: u32,
        on_water: bool,
    ) -> Vec<Reward> {
        let days = day.saturating_sub(self.day).min(30) as u32;
        if self.day == 0 {
            // First met: no back pay.
            self.day = day;
        } else if day > self.day {
            self.day = day;
            for n in cfg.nodes.iter().filter(|n| self.built.contains(&n.id)) {
                for (g, k) in &n.daily {
                    let total = k * days;
                    let to_plot = if self.to_plot {
                        cfg.plot_share.of(total)
                    } else {
                        0
                    };
                    *self.plot_chest.entry(g.clone()).or_default() += to_plot;
                    *self.stash.entry(g.clone()).or_default() += total - to_plot;
                }
            }
        }
        let due: Vec<String> = self
            .commissioned
            .iter()
            .filter(|(_, d)| **d <= day)
            .map(|(id, _)| id.clone())
            .collect();
        let mut out = Vec::new();
        for id in due {
            if let Some(node) = cfg.node(&id) {
                // The builders used the stash's goods for it.
                for (g, n) in self.remaining_bill(node) {
                    let s = self.stash.entry(g).or_default();
                    *s = s.saturating_sub(n);
                }
                self.placed.insert(id.clone(), node.pieces);
                out.push(self.finish(cfg, node, households, on_water));
            }
        }
        self.refresh(cfg, households, on_water);
        out
    }

    /// What the built nodes give, in the tree's order.
    pub fn services(&self, cfg: &TreeConfig) -> Vec<Service> {
        cfg.nodes
            .iter()
            .filter(|n| self.built.contains(&n.id) && n.service != Service::Home)
            .map(|n| n.service)
            .collect()
    }

    pub fn has(&self, cfg: &TreeConfig, service: Service) -> bool {
        self.services(cfg).contains(&service)
    }
}

fn price(cfg: &TreeConfig, good: &str) -> u32 {
    cfg.prices.get(good).copied().unwrap_or(0)
}

fn marked(coins: u32, s: Share) -> u64 {
    (u64::from(coins) * u64::from(s.0)).div_ceil(u64::from(s.1))
}

/// Piece `k`'s goods: the bill spread over the pieces, the remainder on
/// the first ones.
pub fn piece_cost(node: &Node, k: u32) -> Vec<(String, u32)> {
    let p = node.pieces.max(1);
    node.bill
        .iter()
        .filter_map(|(g, n)| {
            let share = n / p + u32::from(k < n % p);
            (share > 0).then(|| (g.clone(), share))
        })
        .collect()
}

/// A growth request as the wire names it (`Request::Growth`'s `act`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrowthAct {
    Take,
    /// Hand over the "you bring" items from the pack.
    Bring,
    /// Pieces placed up to the argument.
    Strike,
    /// The coin options: the player's purse is their own and was charged
    /// where they asked; the town's record takes the goods.
    FillStash,
    BuyBring,
    Commission,
    /// The workshops' share to the player's plot (argument 1) or the stash.
    ToPlot,
}

impl GrowthAct {
    pub const ALL: [GrowthAct; 7] = [
        GrowthAct::Take,
        GrowthAct::Bring,
        GrowthAct::Strike,
        GrowthAct::FillStash,
        GrowthAct::BuyBring,
        GrowthAct::Commission,
        GrowthAct::ToPlot,
    ];

    pub fn code(self) -> u8 {
        Self::ALL.iter().position(|a| *a == self).expect("listed") as u8
    }

    pub fn of_code(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code)).copied()
    }
}

impl Growth {
    /// Serve a wire request: the one rule the board and the strike use,
    /// with the coin options' wallet the player's own (charged where they
    /// asked, so unbounded here). The reward when a node is finished.
    #[allow(clippy::too_many_arguments)]
    pub fn serve(
        &mut self,
        cfg: &TreeConfig,
        act: GrowthAct,
        id: &str,
        arg: u32,
        pack: &mut BTreeMap<String, u32>,
        (households, on_water, day): (u32, bool, u64),
    ) -> Result<Option<Reward>, Refused> {
        let mut wallet = u64::MAX;
        self.daily(cfg, day, households, on_water);
        match act {
            GrowthAct::Take => self.take(cfg, id).map(|()| None),
            GrowthAct::Bring => self.bring(cfg, id, pack).map(|_| None),
            GrowthAct::Strike => self.place_upto(cfg, id, arg, pack, households, on_water),
            GrowthAct::FillStash => self.fill_stash(cfg, id, &mut wallet).map(|_| None),
            GrowthAct::BuyBring => self.buy_bring(cfg, id, &mut wallet).map(|_| None),
            GrowthAct::Commission => self.commission(cfg, id, &mut wallet, day).map(|_| None),
            GrowthAct::ToPlot => {
                self.to_plot = arg != 0;
                Ok(None)
            }
        }
    }
}

/// The node's pieces that should be placed once `struck` of the world
/// site's `total` pieces stand: spread evenly, the last with the last.
pub fn pieces_for(node: &Node, struck: u32, total: u32) -> u32 {
    if total == 0 || struck >= total {
        return node.pieces;
    }
    (u64::from(struck) * u64::from(node.pieces) / u64::from(total)) as u32
}

/// What a smithy's town asks to mend a tool that would cost `coins`
/// elsewhere: three quarters, at least 1 (design 14.3, recommendation
/// taken).
pub fn smithy_mend(coins: u32) -> u32 {
    (coins * 3 / 4).max(1).min(coins.max(1))
}

/// The stage's label by population (design 14.2): the town's own
/// thresholds.
pub fn stage_of(people: u32, village_at: u32, town_at: u32) -> super::Stage {
    if people >= town_at {
        super::Stage::Town
    } else if people >= village_at {
        super::Stage::Village
    } else {
        super::Stage::Hamlet
    }
}

#[cfg(test)]
mod tests;
