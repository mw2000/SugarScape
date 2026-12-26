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

/// Bids and asks that met, best first, each with its price.
type Matches<B, A> = Vec<(u64, B, u64, A)>;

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

    fn auction(&mut self, market: Market, good: usize, engine: &Simulation, flows: &mut Flows) {
        let rate = self.config.government.as_ref().map_or(0, |g| g.sales_tax);
        let everything: u64 = self.agents.values().map(|agent| agent.cash + agent.deposit).sum();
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
                bids.insert((bid, precedence), agent.id);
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
        for number in (0..self.firms.len()).filter(|&number| self.product(number) == good) {
            let id = u32::try_from(number).expect("few firms");
            let draw = u64::MAX - engine.draw(Purpose::Industry, id);
            let ask = self.asking(number);
            // Everyone buys at most one unit, and one more can bound the price.
            for unit in 0..self.firms[number].stock.min(people + 1) {
                asks.insert((ask, (true, unit, draw, u32::MAX - id)), Seller::Firm(number));
            }
        }

        let Some((matches, uniform)) = Self::cross(bids, asks) else { return };
        for (bid, buyer, ask, seller) in matches {
            let price = match market.auction {
                Auction::Uniform => uniform,
                Auction::Discriminatory => u64::midpoint(ask, bid),
            };
            let tax = Self::percent(price, rate);
            let happiness = |agents: &BTreeMap<u32, Agent>, id: u32| {
                let agent = agents[&id];
                let part = |need: u32, held: u64| {
                    f64::from(need) * f64::from(u32::try_from(held).expect("small worlds")).ln()
                };
                let thrift = self.actions.get(&id).and_then(|action| action.thrift);
                part(agent.metabolism[good], agent.wealth[good])
                    + part(thrift.unwrap_or(market.thrift), agent.cash + agent.deposit)
            };
            let before = happiness(&self.agents, buyer);
            let customer = self.agents.get_mut(&buyer).expect("alive");
            customer.wealth[good] += 1;
            customer.cash -= price + tax;
            assert!(happiness(&self.agents, buyer) > before, "a purchase hurt someone");
            match seller {
                Seller::Agent(seller) => {
                    assert_ne!(buyer, seller, "someone traded with themselves");
                    let before = happiness(&self.agents, seller);
                    let merchant = self.agents.get_mut(&seller).expect("alive");
                    merchant.wealth[good] -= 1;
                    merchant.cash += price;
                    if self.config.government.is_some() {
                        merchant.income += price;
                    }
                    assert!(happiness(&self.agents, seller) > before, "a sale hurt someone");
                }
                Seller::Firm(number) => {
                    let firm = &mut self.firms[number];
                    firm.stock -= 1;
                    firm.cash += price;
                    flows.supplied[good] += 1;
                    flows.money.takings += price;
                }
            }
            flows.sold[good] += 1;
            flows.revenue[good] += price;
            flows.money.sales_tax += tax;
            self.treasury += tax;
        }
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
