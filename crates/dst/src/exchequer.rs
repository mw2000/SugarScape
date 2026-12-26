use std::collections::BTreeMap;

use sugarscape_engine::{
    Agent, Auction, Flows, Franchise, Government, Market, Purpose, Simulation,
};

use crate::Oracle;

/// Who sells a unit.
#[derive(Clone, Copy)]
enum Seller {
    Agent(u32),
    Firm(usize),
}

/// Who buys a unit: a person, or a firm that needs it as materials.
#[derive(Clone, Copy)]
enum Buyer {
    Agent(u32),
    Firm(usize),
}

/// Bids and asks that met, best first, each with its price.
type Matches<B, A> = Vec<(u64, B, u64, A)>;

/// Orders by price, then by who goes first: firms after people, earlier units, higher draws.
type Book<T> = BTreeMap<(u64, (bool, u64, u64, u32)), T>;

/// Money: auctions, taxes, and transfers, found by search instead of by formula.
impl Oracle {
    pub(crate) fn exchange(&mut self, market: Market, engine: &Simulation, flows: &mut Flows) {
        let before = self.firms.clone();
        for _ in 0..market.rounds {
            for good in self.goods.clone() {
                self.auction(market, good, engine, flows);
            }
        }
        if let Some(industry) = self.config.industry {
            for (number, firm) in before.into_iter().enumerate() {
                if industry.adjustment == 0 || firm.stock == 0 {
                    continue;
                }
                let asked = self.asking(number);
                let step = Self::percent(asked, industry.adjustment).max(1);
                let is_sold_out = self.firms[number].stock == 0;
                self.firms[number].ask = match (is_sold_out, asked > step) {
                    (true, _) => asked + step,
                    (false, true) => asked - step,
                    (false, false) => 1,
                };
            }
            for good in self.goods.clone() {
                let average = flows.revenue[good].checked_div(flows.sold[good]);
                self.prices[good] = average.unwrap_or(Self::reduced(self.prices[good]));
            }
        }
    }

    /// What a firm wants for a unit: its own price once it has one.
    fn asking(&self, number: usize) -> u64 {
        let own = self.firms[number].ask;
        if own > 0 { own } else { Self::reduced(self.prices[self.product(number)]).max(1) }
    }

    /// A price less a tenth of it.
    fn reduced(price: u64) -> u64 {
        (0..=price).find(|&lower| (price - lower) * 10 <= price).expect("the price itself")
    }

    /// Match the best bids with the best asks while they cross, and find the middle price at
    /// which no one else wants to join.
    pub(crate) fn cross<P: Ord, B, Q: Ord, A>(
        mut bids: BTreeMap<(u64, P), B>,
        mut asks: BTreeMap<(u64, Q), A>,
    ) -> Option<(Matches<B, A>, u64)> {
        let mut matches = Vec::new();
        while let (Some((best, _)), Some((least, _))) =
            (bids.last_key_value(), asks.first_key_value())
        {
            let (bid, ask) = (best.0, least.0);
            if bid < ask {
                break;
            }
            let (_, buyer) = bids.pop_last().expect("a bid");
            let (_, seller) = asks.pop_first().expect("an ask");
            matches.push((bid, buyer, ask, seller));
        }
        let &(last_bid, _, last_ask, _) = matches.last()?;
        let next_bid = bids.last_key_value().map_or(0, |(key, _)| key.0);
        let next_ask = asks.first_key_value().map_or(u64::MAX, |(key, _)| key.0);
        // Any lower and an unserved bidder wants in; any higher and an unserved seller does.
        let clears: Vec<u64> =
            (last_ask..=last_bid).filter(|&price| price >= next_bid && price <= next_ask).collect();
        Some((matches, clears[(clears.len() - 1) / 2]))
    }

    /// Everyone's bids and asks for a good, as far as anyone would trade.
    fn book(
        &self,
        market: Market,
        good: usize,
        engine: &Simulation,
    ) -> (Book<Buyer>, Book<Seller>) {
        let rate = self.config.government.as_ref().map_or(0, |g| g.sales_tax);
        // Nobody can be paid more than all money of agents and firms, and what firms can borrow.
        let everything: u64 =
            self.agents.values().map(|agent| agent.cash + agent.deposit).sum::<u64>()
                + (0..self.firms.len())
                    .filter(|&number| self.firms[number].owner.is_some())
                    .map(|number| self.firms[number].cash + self.borrowable(number))
                    .sum::<u64>();
        let mut bids = BTreeMap::new();
        let mut asks = BTreeMap::new();
        for agent in self.agents.values() {
            let precedence = (engine.draw(Purpose::Auction, agent.id), agent.id);
            let action = self.actions.get(&agent.id).copied().unwrap_or_default();
            let thrift = action.thrift.unwrap_or(market.thrift);
            let pays = |price: u64| price + Self::percent(price, rate);
            // Deposits are worth as much as cash, but only cash pays.
            let money = agent.cash + agent.deposit;
            let wants = |price: u64| {
                let cost = pays(price);
                cost <= agent.cash && cost < money && {
                    let (value, scale) =
                        Self::worth(agent, good, agent.wealth[good] + 1, money - cost, thrift);
                    value >= cost * scale
                }
            };
            let bid = Self::last(everything, wants);
            if bid > 0 {
                let (draw, id) = precedence;
                bids.insert((bid, (true, 0, draw, id)), Buyer::Agent(agent.id));
            }
            let refuses = |price: u64| {
                agent.wealth[good] < 2 || {
                    let kept = agent.wealth[good] - 1;
                    let (value, scale) = Self::worth(agent, good, kept, money + price, thrift);
                    value > price * scale
                }
            };
            let least = Self::last(everything, refuses) + 1;
            // The first price that leaves the markup on top of the least acceptable one.
            let is_low = |price: u64| {
                (price.saturating_sub(least)) * 10_000
                    < least * u64::from(action.markup.unwrap_or(0))
                    || price < least
            };
            let ask = Self::last(everything, is_low) + 1;
            if ask <= everything {
                // The highest draw is served first among the cheapest.
                let (draw, id) = precedence;
                let key = (ask, (false, 0, u64::MAX - draw, u32::MAX - id));
                asks.insert(key, Seller::Agent(agent.id));
            }
        }
        // Firms come after people at the same price, each with one unit before any with its next.
        let people = self.agents.len() as u64;
        let wanted = self.want(good, engine, &mut bids);
        for number in (0..self.firms.len()).filter(|&number| self.product(number) == good) {
            let id = u32::try_from(number).expect("few firms");
            let draw = u64::MAX - engine.draw(Purpose::Industry, id);
            let ask = self.asking(number);
            // Everyone buys at most one unit, firms what they want, and one more can bound the price.
            for unit in 0..self.firms[number].stock.min(people + wanted + 1) {
                asks.insert((ask, (true, unit, draw, u32::MAX - id)), Seller::Firm(number));
            }
        }
        (bids, asks)
    }

    fn auction(&mut self, market: Market, good: usize, engine: &Simulation, flows: &mut Flows) {
        let rate = self.config.government.as_ref().map_or(0, |g| g.sales_tax);
        let (bids, asks) = self.book(market, good, engine);
        let Some((matches, uniform)) = Self::cross(bids, asks) else { return };
        for (bid, buyer, ask, seller) in matches {
            let price = match market.auction {
                Auction::Uniform => uniform,
                Auction::Discriminatory => u64::midpoint(ask, bid),
            };
            let happiness = |agents: &BTreeMap<u32, Agent>, id: u32| {
                let agent = agents[&id];
                let part = |need: u32, held: u64| {
                    f64::from(need) * f64::from(u32::try_from(held).expect("small worlds")).ln()
                };
                let thrift = self.actions.get(&id).and_then(|action| action.thrift);
                part(agent.metabolism[good], agent.wealth[good])
                    + part(thrift.unwrap_or(market.thrift), agent.cash + agent.deposit)
            };
            let customer = match buyer {
                Buyer::Agent(buyer) => {
                    let tax = Self::percent(price, rate);
                    let before = happiness(&self.agents, buyer);
                    let customer = self.agents.get_mut(&buyer).expect("alive");
                    customer.wealth[good] += 1;
                    customer.cash -= price + tax;
                    assert!(happiness(&self.agents, buyer) > before, "a purchase hurt someone");
                    flows.money.sales_tax += tax;
                    self.treasury += tax;
                    Some(buyer)
                }
                Buyer::Firm(number) => {
                    let firm = &mut self.firms[number];
                    // What its cash does not cover, the firm borrows.
                    let loan = price.saturating_sub(firm.cash);
                    firm.debt += loan;
                    firm.cash += loan;
                    firm.cash -= price;
                    firm.materials += 1;
                    flows.money.lent += loan;
                    None
                }
            };
            match seller {
                Seller::Agent(seller) => {
                    assert_ne!(customer, Some(seller), "someone traded with themselves");
                    let before = happiness(&self.agents, seller);
                    let merchant = self.agents.get_mut(&seller).expect("alive");
                    merchant.wealth[good] -= 1;
                    merchant.cash += price;
                    if self.config.government.is_some() {
                        merchant.income += price;
                    }
                    assert!(happiness(&self.agents, seller) > before, "a sale hurt someone");
                    if customer.is_none() {
                        flows.delivered[good] += 1;
                        flows.money.purchases += price;
                    }
                }
                Seller::Firm(number) => {
                    let firm = &mut self.firms[number];
                    firm.stock -= 1;
                    firm.cash += price;
                    if customer.is_some() {
                        flows.supplied[good] += 1;
                        flows.money.takings += price;
                    } else {
                        flows.wholesale[good] += 1;
                    }
                }
            }
            flows.sold[good] += 1;
            flows.revenue[good] += price;
        }
    }

    /// Bid for the materials firms lack to make, in the next tick, what a tenth more than this
    /// tick's crew could, and at least one worker more. A firm bids a tenth above the last price of
    /// the good, short of what a unit makes at the last price of its product, for as many units as
    /// it can pay from its cash and what it can borrow. Gives the units bid for.
    fn want(&self, good: usize, engine: &Simulation, bids: &mut Book<Buyer>) -> u64 {
        let Some(industry) = self.config.industry.filter(|industry| industry.materials > 0) else {
            return 0;
        };
        if self.agents.is_empty() {
            return 0;
        }
        let rate = u64::from(industry.materials);
        // Up to a tenth above the last price of the good, but no more than a unit of it makes.
        let ceiling = self.prices[good] + self.prices[good] / 10;
        let made_here = (0..self.firms.len()).filter(|&number| self.product(number) == good);
        let offered: u64 = made_here.map(|number| self.firms[number].stock).sum();
        let most = self.agents.len() as u64 + offered + 1;
        let mut wanted = 0;
        for number in 0..self.firms.len() {
            let firm = self.firms[number];
            let worth = u128::from(self.prices[self.product(number)]) * 10_000 / u128::from(rate);
            let bid = u64::try_from(worth).unwrap_or(u64::MAX).min(ceiling);
            if self.product(number) == good || firm.owner.is_none() || bid == 0 {
                continue;
            }
            let crew = self.crews.get(number).copied().unwrap_or(0);
            let more = if crew < 10 { 1 } else { crew / 10 };
            let made = self.output(industry, crew + more, firm.capital) / 100_000_000;
            let made = u64::try_from(made).expect("small worlds");
            let lacking = (made * rate).div_ceil(10_000).saturating_sub(firm.materials);
            let id = u32::try_from(number).expect("few firms");
            let draw = engine.draw(Purpose::Industry, id);
            let budget = firm.cash + self.borrowable(number);
            let affordable = Self::last(budget, |units| units * bid <= budget);
            for unit in 0..lacking.min(affordable).min(most) {
                bids.insert((bid, (false, u64::MAX - unit, draw, id)), Buyer::Firm(number));
                wanted += 1;
            }
        }
        wanted
    }

    /// Count votes on the flat rate, comparing everyone with everyone else.
    pub(crate) fn elect(&self, government: &Government) -> Option<u32> {
        let vote = government.vote?;
        let rate = government.income_tax.iter().map(|bracket| bracket[1]).sum::<u32>();
        let mut balance = 0;
        for voter in self.agents.values() {
            let lead: i128 = self
                .agents
                .values()
                .map(|other| i128::from(voter.income) - i128::from(other.income))
                .sum();
            let money = i128::from(voter.cash + voter.deposit);
            let weight = if vote.by == Franchise::Cash { money } else { 1 };
            balance -= lead.signum() * weight;
        }
        Some(match balance.signum() {
            1 => 10_000.min(rate + vote.step),
            0 => rate,
            _ => rate.saturating_sub(vote.step),
        })
    }

    pub(crate) fn govern(&mut self, government: &Government, flows: &mut Flows) {
        for agent in self.agents.values_mut() {
            // Walk through the brackets from the top, taxing what lies above each.
            let mut rest = agent.income;
            let mut due = 0;
            for &[from, rate] in government.income_tax.iter().rev() {
                let above = rest.saturating_sub(from.into());
                due += Self::percent(above, rate);
                rest -= above;
            }
            let income_tax = due.min(agent.cash + agent.deposit);
            let wealth_tax =
                Self::percent(agent.cash + agent.deposit - income_tax, government.wealth_tax);
            agent.income = 0;
            Self::spend(agent, income_tax + wealth_tax, flows);
            self.treasury += income_tax + wealth_tax;
            flows.money.income_tax += income_tax;
            flows.money.uncollected += due - income_tax;
            flows.money.wealth_tax += wealth_tax;
        }
        let mut poor: Vec<_> = self
            .agents
            .values_mut()
            .filter(|agent| {
                government.below.is_none_or(|limit| agent.cash + agent.deposit < u64::from(limit))
            })
            .collect();
        let people = poor.len() as u64;
        // The largest equal payment that the treasury and the mint can cover.
        let funds = self.treasury + u64::from(government.mint);
        let each = (0..=u64::from(government.transfer))
            .rev()
            .find(|each| each * people <= funds)
            .expect("nothing is always affordable");
        let promised = people * u64::from(government.transfer);
        // The mint covers the promise as far as it may, before anyone counts what each can get.
        let issued = if promised > self.treasury {
            (promised - self.treasury).min(government.mint.into())
        } else {
            0
        };
        for agent in &mut poor {
            agent.cash += each;
        }
        self.treasury = self.treasury + issued - each * people;
        flows.money.issued = issued;
        flows.money.transferred = each * people;
        flows.money.shortfall = promised - each * people;
    }

    /// Pay from cash, and what it lacks from the deposit.
    pub(crate) fn spend(agent: &mut Agent, amount: u64, flows: &mut Flows) {
        let lacking = amount.saturating_sub(agent.cash);
        assert!(lacking <= agent.deposit, "a payment beyond someone's money");
        agent.deposit -= lacking;
        agent.cash += lacking;
        agent.cash -= amount;
        flows.money.withdrawn += lacking;
    }

    /// Money for one unit that would leave the agent indifferent at these holdings, as a fraction.
    fn worth(agent: &Agent, good: usize, held: u64, cash: u64, thrift: u32) -> (u64, u64) {
        (u64::from(agent.metabolism[good]) * cash, u64::from(thrift) * held)
    }

    /// Last number up to a limit for which a predicate holds that once false stays false. Zero
    /// if it never holds.
    pub(crate) fn last(limit: u64, holds: impl Fn(u64) -> bool) -> u64 {
        let (mut low, mut high) = (0, limit + 1);
        while high - low > 1 {
            let middle = u64::midpoint(low, high);
            if holds(middle) { low = middle } else { high = middle }
        }
        low
    }

    pub(crate) fn percent(amount: u64, basis_points: u32) -> u64 {
        amount * u64::from(basis_points) / 10_000
    }
}
