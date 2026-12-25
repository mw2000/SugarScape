use std::cmp::Reverse;

use tracing::instrument;

use crate::draws::Purpose;
use crate::{Action, Agent, Auction, Flows, Government, Market, Simulation};

/// A limit price and the slot of the agent who offered it.
type Order = (u64, u32);

impl Simulation {
    /// Auction each good against money, round after round, until a whole round is quiet.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn exchange(&mut self, market: Market, flows: &mut Flows) {
        self.rank(Purpose::Auction);
        self.terms.clear();
        self.terms.extend(self.agents.iter().map(|agent| {
            let wish = self.wishes.binary_search_by_key(&agent.id, |wish| wish.0);
            let action = wish.map_or(Action::default(), |index| self.wishes[index].1);
            [action.thrift.unwrap_or(market.thrift), action.markup.unwrap_or(0)]
        }));
        let tax = self.config.government.as_ref().map_or(0, |government| government.sales_tax);
        for _ in 0..market.rounds {
            let before = flows.sold;
            for good in 0..self.config.goods() {
                self.auction(market, tax, good, flows);
            }
            if flows.sold == before {
                break;
            }
        }
    }

    /// Match the highest bids with the lowest asks. Equal prices go to the higher draw.
    fn auction(&mut self, market: Market, tax: u32, good: usize, flows: &mut Flows) {
        let Self { agents, order, bids, asks, terms, .. } = self;
        bids.clear();
        asks.clear();
        for &(_, slot) in order.iter() {
            let (agent, [thrift, markup]) = (&agents[slot as usize], terms[slot as usize]);
            let bid = Self::before_tax(Self::outlay(agent, good, thrift), tax);
            if bid > 0 {
                bids.push((bid, slot));
            }
            let ask = Self::ask(agent, good, thrift);
            asks.extend(ask.map(|ask| (Self::marked_up(ask, markup), slot)));
        }
        // Stable sorts keep the order of the draws.
        bids.sort_by_key(|&(price, _)| Reverse(price));
        asks.sort_by_key(|&(price, _)| price);
        let matched = bids.iter().zip(asks.iter()).take_while(|(bid, ask)| bid.0 >= ask.0).count();
        if matched == 0 {
            return;
        }
        let clearing = Self::clearing_price(bids, asks, matched);
        for (&(bid, buyer), &(ask, seller)) in bids.iter().zip(asks.iter()).take(matched) {
            let price = match market.auction {
                Auction::Uniform => clearing,
                Auction::Discriminatory => ask + (bid - ask) / 2,
            };
            let duty = Government::share(price, tax);
            let buyer = &mut agents[buyer as usize];
            buyer.wealth[good] += 1;
            buyer.cash -= price + duty;
            let seller = &mut agents[seller as usize];
            seller.wealth[good] -= 1;
            seller.cash += price;
            if self.config.government.is_some() {
                seller.income += price;
            }
            flows.sold[good] += 1;
            flows.revenue[good] += price;
            flows.money.sales_tax += duty;
        }
    }

    /// Middle of the prices at which exactly the matched orders want to trade.
    fn clearing_price(bids: &[Order], asks: &[Order], matched: usize) -> u64 {
        let excluded_bid = bids.get(matched).map_or(0, |order| order.0);
        let excluded_ask = asks.get(matched).map_or(u64::MAX, |order| order.0);
        let low = asks[matched - 1].0.max(excluded_bid);
        let high = bids[matched - 1].0.min(excluded_ask);
        assert!(low <= high, "a matched market clears");
        low + (high - low) / 2
    }

    /// Most money an agent parts with for one more unit.
    ///
    /// Money enters welfare like a good with metabolism `thrift`, so this is the buyer's side of
    /// barter: the rate of substitution after the purchase still covers the price.
    fn outlay(agent: &Agent, good: usize, thrift: u32) -> u64 {
        let need = u128::from(agent.metabolism[good]);
        let after = u128::from(agent.wealth[good]) + 1;
        let most = need * u128::from(agent.cash) / (u128::from(thrift) * after + need);
        u64::try_from(most).expect("less than the agent's cash")
    }

    /// Least money an agent takes for one unit, unless it needs all it has.
    fn ask(agent: &Agent, good: usize, thrift: u32) -> Option<u64> {
        let need = u128::from(agent.metabolism[good]);
        let kept = u128::from(agent.wealth[good]) - 1;
        let margin = (u128::from(thrift) * kept).checked_sub(need)?;
        // Without cash, the rate after the sale rises with the price at most as fast as the price.
        if agent.cash == 0 {
            return Some(1);
        }
        let least = (margin > 0).then(|| (need * u128::from(agent.cash)).div_ceil(margin))?;
        Some(u64::try_from(least).expect("a stock of money times a metabolism"))
    }

    /// A price raised by a share of itself, rounded up in the seller's favor.
    fn marked_up(ask: u64, markup: u32) -> u64 {
        let whole = u128::from(Government::WHOLE);
        let price = (u128::from(ask) * (whole + u128::from(markup))).div_ceil(whole);
        u64::try_from(price).expect("about a hundred times a stock of money times a metabolism")
    }

    /// Highest price that with its tax stays within an outlay.
    fn before_tax(outlay: u64, tax: u32) -> u64 {
        let whole = u128::from(Government::WHOLE);
        let price = ((u128::from(outlay) + 1) * whole).div_ceil(whole + u128::from(tax)) - 1;
        u64::try_from(price).expect("at most the outlay")
    }
}
