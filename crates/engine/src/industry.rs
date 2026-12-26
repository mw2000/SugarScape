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
    /// Share by which a firm moves its own price each tick. Zero makes all firms ask a tenth less
    /// than the last price.
    pub adjustment: u32,
    /// Ticks without a dividend or growth after which an owner closes a firm, and within which a
    /// new firm must earn back its capital. Zero keeps the number of firms fixed.
    pub patience: u32,
    /// Parts of a unit of the other good used up for each unit a firm makes, below one whole.
    /// Zero means firms need none. At a whole or more, neither good could pay for the other.
    pub materials: u32,
    /// Most new firms per good and tick.
    pub entrants: u32,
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
            adjustment: 0,
            patience: 0,
            materials: 0,
            entrants: 1,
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

    /// Most firms there can ever be at once.
    pub(crate) fn firms_max(&self) -> u32 {
        if self.patience > 0 { Config::FIRMS_MAX } else { self.firms }
    }

    /// Whether a new firm would earn back the capital put into it before its founder gives up,
    /// at today's prices and wage and with the best crew it can pay from its own cash. A unit is
    /// worth its price less the materials it uses up.
    fn pays_back(&self, prices: [u64; 2], wage: u64, people: u64, tick: u32) -> bool {
        let (capital, price, added) = (self.capital.into(), prices[0], self.added(prices));
        let mut recruiter = Recruiter {
            number: 0,
            price: added,
            budget: self.cash.into(),
            capital,
            crew: 0,
            parts: self.parts(0, capital, tick),
            cap: u64::MAX,
            limit: u64::MAX,
        };
        let (mut crew, mut parts) = (0, recruiter.parts);
        while crew < people && recruiter.advance(*self, tick) >= wage {
            (crew, parts) = (recruiter.crew, recruiter.parts);
        }
        let scale = u128::from(Self::SCALE);
        let worn = Government::share(capital, self.depreciation);
        let cost =
            scale * (u128::from(wage) * u128::from(crew) + u128::from(price) * u128::from(worn));
        let profit = (u128::from(added) * u128::from(parts)).saturating_sub(cost);
        profit * u128::from(self.patience) >= scale * u128::from(price) * u128::from(capital)
    }

    /// What a unit adds at the prices of a product and its input, once its materials are paid.
    fn added(&self, [price, input]: [u64; 2]) -> u64 {
        price.saturating_sub(Government::share(input, self.materials))
    }

    /// Units of materials that making some units uses up, rounded up against the firm.
    fn used(&self, units: u64) -> u64 {
        (u128::from(units) * u128::from(self.materials))
            .div_ceil(Government::WHOLE.into())
            .try_into()
            .expect("the limits bound output")
    }

    /// Materials a firm needs to make, in the next tick, what a tenth more than a crew could, and
    /// at least one worker more.
    pub(crate) fn needs(&self, firm: &Firm, crew: u64, tick: u32) -> u64 {
        self.used(self.parts(crew + (crew / 10).max(1), firm.capital, tick) / Self::SCALE)
    }

    /// Most output, in parts of a unit, that a firm's materials allow.
    fn cap(&self, firm: &Firm) -> u64 {
        match self.materials {
            0 => u64::MAX,
            rate => {
                let units = u128::from(firm.materials) * u128::from(Government::WHOLE);
                let units = u64::try_from(units / u128::from(rate)).unwrap_or(u64::MAX);
                units.saturating_mul(Self::SCALE)
            }
        }
    }

    /// Most units one firm can make in a tick in a world of this size, whatever technology an
    /// intervention gives it.
    pub(crate) fn output_max(&self, cells: u32) -> u64 {
        let best = Self {
            productivity: Config::PRODUCTIVITY_MAX,
            automation: Government::WHOLE,
            arrival: 0,
            ..*self
        };
        best.parts(cells.into(), Config::CAPITAL_MAX.into(), Config::TICKS_MAX) / Self::SCALE
    }
}

/// One firm. Its number decides what it makes. A closed firm leaves all zeros and no owner, and
/// its number to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Firm {
    /// Living agent who receives the profit. Nobody only for a closed firm, or when nobody is
    /// alive.
    pub owner: Option<u32>,
    /// Money held.
    pub cash: u64,
    /// Finished goods not yet sold.
    pub stock: u64,
    /// Units of the other good bought to make its own. Zero where firms need none.
    pub materials: u64,
    /// Units of its own product turned into means of production.
    pub capital: u64,
    /// Money owed to the bank.
    pub debt: u64,
    /// Least money the firm takes for a unit. Zero until it has set its own price.
    pub ask: u64,
    /// Ticks since the firm last paid a dividend or ended a tick with more capital. Only counted
    /// where owners lose patience.
    pub idle: u32,
}

/// A firm while it bids for one worker after another.
struct Recruiter {
    number: u32,
    /// What a unit adds once its materials are paid.
    price: u64,
    budget: u64,
    capital: u64,
    crew: u64,
    /// Output with the crew so far, as far as materials reach.
    parts: u64,
    /// Most output the firm's materials allow.
    cap: u64,
    /// The last bid.
    limit: u64,
}

impl Recruiter {
    /// Most the firm would pay each worker for having one more. Never above the last bid, so that
    /// a crew fills up from the first worker.
    fn advance(&mut self, industry: Industry, tick: u32) -> u64 {
        self.crew += 1;
        let parts = industry.parts(self.crew, self.capital, tick).min(self.cap);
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
        let open = (0..).zip(&self.firms).filter(|(_, firm)| firm.owner.is_some());
        self.turns.extend(open.map(|(number, _)| number));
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
        self.bids.clear();
        if !self.turns.is_empty() {
            self.bid_for_labor(industry);
        }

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
            (units * u128::from(agent.money())).div_ceil(thrift * u128::from(agent.wealth[good]))
        });
        let wage = u64::try_from(worth.sum::<u128>()).expect("money times two settings");
        Some(Self::marked_up(wage.max(1), action.markup.unwrap_or(0)))
    }

    /// List what firms would pay for one more worker at a time, best first, as far as someone
    /// asks no more, and then the best bid left.
    ///
    /// A firm's next bid is never above its last, so the best bid left is always some firm's next.
    fn bid_for_labor(&mut self, industry: Industry) {
        let room = self.config.credit.map_or(0, |credit| self.room(credit));
        let Self { config, firms, bids, asks, turns, prices, .. } = self;
        let mut recruiters: Vec<Recruiter> = turns
            .iter()
            .map(|&number| {
                let firm = &firms[number as usize];
                let (goods, good) = (config.goods(), number as usize % config.goods());
                let price = prices[good];
                let line = config.credit.map_or(0, |credit| credit.line(firm, price, room));
                Recruiter {
                    number,
                    price: industry.added([price, prices[(good + 1) % goods]]),
                    budget: firm.cash + line,
                    capital: firm.capital,
                    crew: 0,
                    parts: industry.parts(0, firm.capital, self.tick).min(industry.cap(firm)),
                    cap: industry.cap(firm),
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

    /// Make goods as far as materials reach, wear capital out, and put some of the product back
    /// into it if that pays.
    fn produce(&mut self, industry: Industry, flows: &mut Flows) {
        let interest = self.config.credit.map_or(0, |credit| credit.interest);
        let cost = u64::from(industry.depreciation) + u64::from(interest);
        let goods = self.config.goods();
        for (number, (firm, &crew)) in self.firms.iter_mut().zip(&self.crews).enumerate() {
            let good = number % goods;
            let parts = industry.parts(crew, firm.capital, self.tick).min(industry.cap(firm));
            let made = parts / Industry::SCALE;
            let used = industry.used(made);
            firm.materials -= used;
            flows.used[(number + 1) % goods] += used;
            firm.stock += made;
            flows.produced[good] += made;
            let (opening, is_open) = (firm.capital, firm.owner.is_some());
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
            if industry.patience > 0 && is_open {
                firm.idle = if firm.capital > opening { 0 } else { firm.idle + 1 };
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

    /// Found firms for each good, if one pays, with the money and goods of people who can spare
    /// them, by lot. Nobody founds two for the same good in one tick.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn found(&mut self, industry: Industry, next: u32, flows: &mut Flows) {
        // Without a wage, the cheapest worker would come for what they asked.
        let least = self.asks.first().map_or(0, |ask| ask.0);
        let wage = flows.money.wages.checked_div(flows.employed.into()).unwrap_or(least);
        let (cash, capital) = (u64::from(industry.cash), u64::from(industry.capital));
        let goods = self.config.goods();
        for good in 0..goods {
            let prices = [self.prices[good], self.prices[(good + 1) % goods]];
            if prices[0] == 0 || !industry.pays_back(prices, wage, self.asks.len() as u64, next) {
                continue;
            }
            let draws = Draws(self.config.seed);
            let able = self.agents.iter().enumerate().filter(|(_, agent)| {
                agent.money() >= cash
                    && agent.wealth[good] > capital + u64::from(agent.metabolism[good])
            });
            let mut founders: Vec<_> = able
                .map(|(slot, agent)| {
                    Reverse((draws.value(Purpose::Founding, self.tick, agent.id), agent.id, slot))
                })
                .collect();
            let entrants = industry.entrants as usize;
            if entrants < founders.len() {
                founders.select_nth_unstable(entrants);
                founders.truncate(entrants);
            }
            founders.sort_unstable();
            let mut numbers = (good..Config::FIRMS_MAX as usize).step_by(self.config.goods());
            for Reverse((_, id, slot)) in founders {
                let is_closed =
                    |&number: &usize| self.firms.get(number).is_none_or(|f| f.owner.is_none());
                let Some(number) = numbers.find(is_closed) else { break };
                let founder = &mut self.agents[slot];
                founder.raise(cash, &mut flows.money);
                founder.cash -= cash;
                founder.wealth[good] -= capital;
                flows.money.staked += cash;
                flows.staked[good] += capital;
                flows.founded += 1;
                if number >= self.firms.len() {
                    self.firms.resize(number + 1, Firm::default());
                }
                self.firms[number] = Firm { owner: Some(id), cash, capital, ..Firm::default() };
            }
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
