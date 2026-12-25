use std::collections::BTreeMap;

use sugarscape_engine::{Agent, Auction, Flows, Government, Market, Purpose, Simulation};

use crate::Oracle;

/// Money: auctions, taxes, and transfers, found by search instead of by formula.
impl Oracle {
    pub(crate) fn exchange(&mut self, market: Market, engine: &Simulation, flows: &mut Flows) {
        for _ in 0..market.rounds {
            for good in self.goods.clone() {
                self.auction(market, good, engine, flows);
            }
        }
    }

    fn auction(&mut self, market: Market, good: usize, engine: &Simulation, flows: &mut Flows) {
        let rate = self.config.government.as_ref().map_or(0, |g| g.sales_tax);
        let everything: u64 = self.agents.values().map(|agent| agent.cash).sum();
        let mut bids = BTreeMap::new();
        let mut asks = BTreeMap::new();
        for agent in self.agents.values() {
            let precedence = (engine.draw(Purpose::Auction, agent.id), agent.id);
            let action = self.actions.get(&agent.id).copied().unwrap_or_default();
            let thrift = action.thrift.unwrap_or(market.thrift);
            let pays = |price: u64| price + Self::percent(price, rate);
            let wants = |price: u64| {
                let cost = pays(price);
                cost < agent.cash && {
                    let (value, scale) =
                        Self::worth(agent, good, agent.wealth[good] + 1, agent.cash - cost, thrift);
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
                    let (value, scale) = Self::worth(agent, good, kept, agent.cash + price, thrift);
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
                asks.insert((ask, u64::MAX - draw, u32::MAX - id), agent.id);
            }
        }

        let mut matches = Vec::new();
        while let (Some((&best, &buyer)), Some((&least, &seller))) =
            (bids.last_key_value(), asks.first_key_value())
        {
            if best.0 < least.0 {
                break;
            }
            matches.push((best.0, buyer, least.0, seller));
            bids.remove(&best);
            asks.remove(&least);
        }
        let Some(&(last_bid, _, last_ask, _)) = matches.last() else { return };
        let next_bid = bids.last_key_value().map_or(0, |(key, _)| key.0);
        let next_ask = asks.first_key_value().map_or(u64::MAX, |(key, _)| key.0);
        // Any lower and an unserved bidder wants in; any higher and an unserved seller does.
        let clears: Vec<u64> =
            (last_ask..=last_bid).filter(|&price| price >= next_bid && price <= next_ask).collect();
        let uniform = clears[(clears.len() - 1) / 2];

        for (bid, buyer, ask, seller) in matches {
            assert_ne!(buyer, seller, "someone traded with themselves");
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
                    + part(thrift.unwrap_or(market.thrift), agent.cash)
            };
            let before = [buyer, seller].map(|id| happiness(&self.agents, id));
            let customer = self.agents.get_mut(&buyer).expect("alive");
            customer.wealth[good] += 1;
            customer.cash -= price + tax;
            let merchant = self.agents.get_mut(&seller).expect("alive");
            merchant.wealth[good] -= 1;
            merchant.cash += price;
            if self.config.government.is_some() {
                merchant.income += price;
            }
            let after = [buyer, seller].map(|id| happiness(&self.agents, id));
            assert!(after[0] > before[0] && after[1] > before[1], "a sale hurt someone");
            flows.sold[good] += 1;
            flows.revenue[good] += price;
            flows.money.sales_tax += tax;
            self.treasury += tax;
        }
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
            let income_tax = if due > agent.cash { agent.cash } else { due };
            let wealth_tax = Self::percent(agent.cash - income_tax, government.wealth_tax);
            agent.income = 0;
            agent.cash -= income_tax + wealth_tax;
            self.treasury += income_tax + wealth_tax;
            flows.money.income_tax += income_tax;
            flows.money.uncollected += due - income_tax;
            flows.money.wealth_tax += wealth_tax;
        }
        let mut poor: Vec<_> = self
            .agents
            .values_mut()
            .filter(|agent| government.below.is_none_or(|limit| agent.cash < u64::from(limit)))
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

    /// Money for one unit that would leave the agent indifferent at these holdings, as a fraction.
    fn worth(agent: &Agent, good: usize, held: u64, cash: u64, thrift: u32) -> (u64, u64) {
        (u64::from(agent.metabolism[good]) * cash, u64::from(thrift) * held)
    }

    /// Last number up to a limit for which a predicate holds that once false stays false. Zero
    /// if it never holds.
    fn last(limit: u64, holds: impl Fn(u64) -> bool) -> u64 {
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
