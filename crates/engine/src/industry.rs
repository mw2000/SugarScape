use std::cmp::Reverse;
use std::collections::BinaryHeap;

use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::draws::{Draws, Purpose};
use crate::workers::split;
use crate::{Action, Config, Flows, Government, Simulation, Workers};

/// Firms that turn labor and capital into goods. Rates are in basis points.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Industry {
    /// Number of firms, at most one per founder. With two goods they make them by turns.
    pub firms: u32,
    /// Money each firm starts with, and keeps before it pays its owner.
    pub cash: u32,
    /// Capital each firm starts with.
    pub capital: u32,
    /// Output per tick of one worker with one unit of capital.
    pub productivity: u32,
    /// Share of capital that wears out per tick.
    pub depreciation: u32,
    /// Work that a unit of capital does by itself, as a share of a worker's.
    pub automation: u32,
    /// Completed ticks from which capital can work by itself.
    pub arrival: u32,
}

impl Default for Industry {
    fn default() -> Self {
        Self {
            firms: 10,
            cash: 1_000,
            capital: 100,
            productivity: 40_000,
            depreciation: 500,
            automation: 0,
            arrival: 0,
        }
    }
}

impl Industry {
    /// Parts of a unit of output that `parts` counts.
    const SCALE: u64 = 100_000_000;

    /// Output of a crew in parts of a unit: `productivity * sqrt(work) * capital^(1/4)`, where
    /// work is the crew plus what capital does by itself.
    fn parts(&self, crew: u64, capital: u64, tick: u32) -> u64 {
        let automation = if tick >= self.arrival { self.automation } else { 0 };
        let work = u128::from(Government::WHOLE) * u128::from(crew)
            + u128::from(automation) * u128::from(capital);
        let root = (u128::from(capital) * u128::from(Self::SCALE)).isqrt();
        let square = u128::from(self.productivity).pow(2) * root * work;
        u64::try_from(square.isqrt()).expect("the limits bound output")
    }

    /// Most units one firm can make in a tick in a world of this size.
    pub(crate) fn output_max(&self, cells: u32) -> u64 {
        self.parts(cells.into(), Config::CAPITAL_MAX.into(), Config::TICKS_MAX) / Self::SCALE
    }
}

/// One firm. Its number decides what it makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Firm {
    /// Living agent who receives the profit. Nobody only when nobody is alive.
    pub owner: Option<u32>,
    /// Money held.
    pub cash: u64,
    /// Finished goods not yet sold.
    pub stock: u64,
    /// Units of its own product turned into means of production.
    pub capital: u64,
    /// Money owed to the bank.
    pub debt: u64,
}

/// A firm while it bids for one worker after another.
struct Recruiter {
    number: u32,
    price: u64,
    budget: u64,
    capital: u64,
    crew: u64,
    /// Output with the crew so far.
    parts: u64,
    /// The last bid.
    limit: u64,
}

impl Recruiter {
    /// Most the firm would pay each worker for having one more. Never above the last bid, so that
    /// a crew fills up from the first worker.
    fn advance(&mut self, industry: Industry, tick: u32) -> u64 {
        self.crew += 1;
        let parts = industry.parts(self.crew, self.capital, tick);
        let worth =
            u128::from(self.price) * u128::from(parts - self.parts) / u128::from(Industry::SCALE);
        let worth = u64::try_from(worth).unwrap_or(u64::MAX);
        self.parts = parts;
        self.limit = self.limit.min(worth).min(self.budget / self.crew);
        self.limit
    }
}

impl Simulation {
    /// Auction this tick's labor among firms and people, then produce.
    ///
    /// Workers ask for what the harvest they give up is worth to them. Firms bid the value of
    /// what each further worker adds, as far as cash and credit reach. Everyone gets one wage.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn employ(
        &mut self,
        industry: Industry,
        actions: &[Action],
        workers: &dyn Workers,
        flows: &mut Flows,
    ) {
        self.rank(Purpose::Labor);
        let draws = Draws(self.config.seed);
        self.turns.clear();
        self.turns.extend(0..industry.firms);
        self.turns.sort_unstable_by_key(|&firm| {
            Reverse((draws.value(Purpose::Industry, self.tick, firm), firm))
        });
        self.number();
        let mut asks = std::mem::take(&mut self.asks);
        asks.clear();
        let parts = split(workers, self.agents.len(), |slots| {
            let ask = |slot: usize| {
                let action = actions.get(slot).copied().unwrap_or_default();
                Some((self.reservation_wage(slot, action)?, self.ranks[slot]))
            };
            slots.filter_map(ask).collect::<Vec<_>>()
        });
        parts.for_each(|part| asks.extend(part));
        asks.sort_unstable();
        self.asks = asks;
        self.bid_for_labor(industry);

        let Self { agents, firms, order, bids, asks, matches, employed, crews, .. } = self;
        employed.clear();
        employed.resize(agents.len(), false);
        crews.clear();
        crews.resize(firms.len(), 0);
        let wage = Self::cross(bids.iter().copied(), asks.iter().copied(), matches).unwrap_or(0);
        for &((_, firm), (_, rank)) in matches.iter() {
            crews[firm as usize] += 1;
            let firm = &mut firms[firm as usize];
            let loan = wage.saturating_sub(firm.cash);
            firm.debt += loan;
            firm.cash = firm.cash + loan - wage;
            flows.money.lent += loan;
            let slot = order[rank as usize].1 as usize;
            let worker = &mut agents[slot];
            worker.earn(wage, self.config.government.is_some());
            employed[slot] = true;
            self.proposals[slot] = worker.position;
            flows.money.wages += wage;
            flows.employed += 1;
        }
        self.produce(industry, flows);
    }

    /// Least wage for which an agent gives up its harvest, if it is free to work and has enough
    /// to eat without one. Rounded up for each good.
    fn reservation_wage(&self, slot: usize, action: Action) -> Option<u64> {
        let agent = &self.agents[slot];
        let goods = 0..self.config.goods();
        let is_fed = |good: usize| agent.wealth[good] > u64::from(agent.metabolism[good]);
        if action.path.is_some() || !goods.clone().all(is_fed) {
            return None;
        }
        let market = self.config.market.expect("an industry sells at a market");
        let thrift = u128::from(action.thrift.unwrap_or(market.thrift));
        let site = self.proposals[slot] as usize;
        let worth = goods.map(|good| {
            let units = u128::from(self.land[good][site]) * u128::from(agent.metabolism[good]);
            (units * u128::from(agent.cash)).div_ceil(thrift * u128::from(agent.wealth[good]))
        });
        let wage = u64::try_from(worth.sum::<u128>()).expect("money times two settings");
        Some(Self::marked_up(wage.max(1), action.markup.unwrap_or(0)))
    }

    /// List what firms would pay for one more worker at a time, best first, as far as someone
    /// asks no more, and then the best bid left.
    ///
    /// A firm's next bid is never above its last, so the best bid left is always some firm's next.
    fn bid_for_labor(&mut self, industry: Industry) {
        let Self { config, firms, bids, asks, turns, prices, .. } = self;
        bids.clear();
        // Everyone gets the same part of what the bank can still lend.
        let room = config.credit.map_or(0, |credit| {
            let loans = firms.iter().map(|firm| firm.debt).sum::<u64>();
            self.bank.capacity(credit).saturating_sub(loans) / u64::from(industry.firms)
        });
        let mut recruiters: Vec<Recruiter> = turns
            .iter()
            .map(|&number| {
                let firm = &firms[number as usize];
                let price = prices[number as usize % config.goods()];
                let line = config.credit.map_or(0, |credit| credit.line(firm, price, room));
                Recruiter {
                    number,
                    price,
                    budget: firm.cash + line,
                    capital: firm.capital,
                    crew: 0,
                    parts: industry.parts(0, firm.capital, self.tick),
                    limit: u64::MAX,
                }
            })
            .collect();
        // Equal bids go to the earlier turn.
        let mut next: BinaryHeap<(u64, Reverse<usize>)> = recruiters
            .iter_mut()
            .enumerate()
            .map(|(turn, recruiter)| (recruiter.advance(industry, self.tick), Reverse(turn)))
            .collect();
        for &(ask, _) in asks.iter().chain([&(u64::MAX, 0)]) {
            let Some((bid, Reverse(turn))) = next.pop() else { break };
            let recruiter = &mut recruiters[turn];
            bids.push((bid, recruiter.number));
            if bid < ask {
                break;
            }
            next.push((recruiter.advance(industry, self.tick), Reverse(turn)));
        }
    }

    /// Make goods, wear capital out, and put some of the product back into it if that pays.
    fn produce(&mut self, industry: Industry, flows: &mut Flows) {
        let interest = self.config.credit.map_or(0, |credit| credit.interest);
        let cost = u64::from(industry.depreciation) + u64::from(interest);
        for (number, (firm, &crew)) in self.firms.iter_mut().zip(&self.crews).enumerate() {
            let good = number % self.config.goods();
            let made = industry.parts(crew, firm.capital, self.tick) / Industry::SCALE;
            firm.stock += made;
            flows.produced[good] += made;
            let worn = Government::share(firm.capital, industry.depreciation);
            firm.capital -= worn;
            flows.worn += worn;

            let room = u64::from(Config::CAPITAL_MAX) - firm.capital;
            // Growth comes on top of replacement, or rounding would keep small firms small.
            let added = (worn + (firm.capital / 10).max(1)).min(firm.stock).min(room);
            let gain = industry.parts(crew, firm.capital + added, self.tick)
                - industry.parts(crew, firm.capital, self.tick);
            if gain >= added * cost * (Industry::SCALE / u64::from(Government::WHOLE)) {
                firm.stock -= added;
                firm.capital += added;
                flows.invested[good] += added;
            }
        }
    }

    /// Give the firms of the dead to their eldest child, or else to anyone by lot.
    pub(crate) fn succeed(&mut self) {
        let is_alive = |id: u32| self.agents.binary_search_by_key(&id, |agent| agent.id).is_ok();
        let mut vacant: Vec<(u32, usize)> = self
            .firms
            .iter()
            .enumerate()
            .filter_map(|(number, firm)| Some((firm.owner.filter(|&id| !is_alive(id))?, number)))
            .collect();
        if self.config.inheritance {
            for agent in &self.agents {
                if vacant.is_empty() {
                    break;
                }
                let Some(origin) = agent.origin else { continue };
                vacant.retain(|&(owner, number)| {
                    let is_heir = origin.parents.contains(&owner);
                    if is_heir {
                        self.firms[number].owner = Some(agent.id);
                    }
                    !is_heir
                });
            }
        }
        for (_, number) in vacant {
            self.firms[number].owner = self.lot(number);
        }
    }

    /// Any living agent, all equally likely.
    pub(crate) fn lot(&self, number: usize) -> Option<u32> {
        let number = u32::try_from(number).expect("few firms");
        let draw = u128::from(self.draw(Purpose::Succession, number));
        let slot = usize::try_from((draw * self.agents.len() as u128) >> 64).expect("a slot");
        self.agents.get(slot).map(|agent| agent.id)
    }
}
