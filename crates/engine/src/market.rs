use std::cmp::Reverse;

use tracing::instrument;

use crate::draws::Purpose;
use crate::workers::split;
use crate::{Action, Agent, Auction, Flows, Government, Industry, Market, Simulation, Workers};

/// A limit price and who offered it: a rank, or a firm. The context says which.
pub(crate) type Order = (u64, u32);

/// Everyone's limit prices for one good.
///
/// Prices stay from round to round. Only those who traded since have new ones.
#[derive(Clone, Debug, Default)]
pub(crate) struct Book {
    /// Per rank: the highest price as a buyer, or zero for no order.
    bids: Vec<u64>,
    /// Per rank: the lowest price as a seller, or the highest number for no order.
    asks: Vec<u64>,
    /// Ranks of those whose prices are out of date, each once.
    traders: Vec<u32>,
    /// Per rank: whether it is among the traders.
    stale: Vec<bool>,
    /// The last clearing price. It only decides how much work the next auction takes.
    guess: u64,
    /// The bids and then the asks that can matter in this auction, best first.
    best: [Vec<Order>; 2],
}

impl Book {
    /// Start a tick in which nobody has a price yet. Takes everyone's rank, by slot: pricing them
    /// in that order walks through memory in a straight line.
    fn open(&mut self, ranks: &[u32]) {
        self.bids.resize(ranks.len(), 0);
        self.asks.resize(ranks.len(), 0);
        self.traders.clear();
        self.traders.extend(ranks);
        self.stale.clear();
        self.stale.resize(ranks.len(), true);
    }

    fn outdate(&mut self, rank: u32) {
        if !std::mem::replace(&mut self.stale[rank as usize], true) {
            self.traders.push(rank);
        }
    }

    /// Sort the best orders of each side, at least one more than can be matched when firms also
    /// offer some units, cheapest first, and want some, dearest first.
    ///
    /// Take any price. If the last match is above it, all matched bids are, and if it is not, all
    /// matched asks are at or below it. So the larger of these two groups bounds the matches.
    fn shortlist(&mut self, units: &[Order], wants: &[Order]) {
        let Self { bids, asks, guess, best: [best_bids, best_asks], .. } = self;
        let bound = |pivot: u64| {
            let buyers = bids.iter().filter(|&&bid| bid > pivot).count()
                + wants.partition_point(|want| want.0 > pivot);
            let sellers = asks.iter().filter(|&&ask| ask <= pivot).count();
            buyers.max(sellers + units.partition_point(|unit| unit.0 <= pivot))
        };
        // With a glut the price is that of the firms, and every bid from there on is served.
        let least = units.first().map_or(0, |unit| unit.0);
        let most = bound(*guess).min(bound(least.saturating_sub(1))) + 1;
        Self::select(best_bids, bids, most, |price| !price);
        Self::select(best_asks, asks, most, |price| price);
    }

    /// The first orders by the key of their price and then by rank.
    fn select(best: &mut Vec<Order>, prices: &[u64], most: usize, key: impl Fn(u64) -> u64) {
        // One number compares much faster than a pair.
        let place = |&(price, rank): &Order| u128::from(key(price)) << 32 | u128::from(rank);
        best.clear();
        best.extend(prices.iter().copied().zip(0..).filter(|&(price, _)| key(price) < u64::MAX));
        if most < best.len() {
            best.select_nth_unstable_by_key(most, place);
            best.truncate(most);
        }
        best.sort_unstable_by_key(place);
    }
}

impl Simulation {
    /// Auction each good against money, round after round, until a whole round is quiet.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn exchange(&mut self, market: Market, workers: &dyn Workers, flows: &mut Flows) {
        self.rank(Purpose::Auction);
        self.number();
        self.terms.clear();
        self.terms.extend(self.agents.iter().map(|agent| {
            let wish = self.wishes.binary_search_by_key(&agent.id, |wish| wish.0);
            let action = wish.map_or(Action::default(), |index| self.wishes[index].1);
            [action.thrift.unwrap_or(market.thrift), action.markup.unwrap_or(0)]
        }));
        for book in &mut self.books {
            book.open(&self.ranks);
        }
        self.offered.clear();
        self.offered.extend(self.firms.iter().map(|firm| firm.stock));
        let tax = self.config.government.as_ref().map_or(0, |government| government.sales_tax);
        for _ in 0..market.rounds {
            let before = flows.sold;
            for good in 0..self.config.goods() {
                self.reprice(good, tax, workers);
                self.auction(market, tax, good, flows);
            }
            if flows.sold == before {
                break;
            }
        }
        if let Some(industry) = self.config.industry {
            self.adjust(industry);
            for good in 0..self.config.goods() {
                let price = &mut self.prices[good];
                *price = match flows.sold[good] {
                    0 => *price - *price / 10,
                    sold => flows.revenue[good] / sold,
                };
            }
        }
    }

    /// Every firm that had something to sell asks for more if it sold out, and else for less.
    fn adjust(&mut self, industry: Industry) {
        if industry.adjustment == 0 {
            return;
        }
        for number in 0..self.firms.len() {
            if self.offered[number] == 0 {
                continue;
            }
            let ask = self.asked(number);
            let change = Government::share(ask, industry.adjustment).max(1);
            let firm = &mut self.firms[number];
            firm.ask =
                if firm.stock == 0 { ask + change } else { ask.saturating_sub(change).max(1) };
        }
    }

    /// Least a firm takes for a unit. Without a price of its own, it takes a tenth less than the
    /// last price rather than keep its stock.
    fn asked(&self, number: usize) -> u64 {
        let last = self.prices[number % self.config.goods()];
        match self.firms[number].ask {
            0 => (last - last / 10).max(1),
            ask => ask,
        }
    }

    /// Renew the prices of everyone who traded since the last auction of a good.
    fn reprice(&mut self, good: usize, tax: u32, workers: &dyn Workers) {
        let Self { agents, order, terms, books, .. } = self;
        let Book { bids, asks, traders, stale, .. } = &mut books[good];
        let parts = split(workers, traders.len(), |part| {
            let price = |&rank: &u32| {
                let slot = order[rank as usize].1 as usize;
                let (agent, [thrift, markup]) = (&agents[slot], terms[slot]);
                let bid = Self::before_tax(Self::outlay(agent, good, thrift), tax);
                let ask = Self::ask(agent, good, thrift);
                (rank as usize, bid, ask.map_or(u64::MAX, |ask| Self::marked_up(ask, markup)))
            };
            traders[part].iter().map(price).collect::<Vec<_>>()
        });
        for (rank, bid, ask) in parts.flatten() {
            (bids[rank], asks[rank], stale[rank]) = (bid, ask, false);
        }
        traders.clear();
    }

    /// Units that firms offer, cheapest first. At one price, one of each firm comes before the
    /// next of any.
    fn supply(&self, good: usize, wanted: usize) -> Vec<Order> {
        // One more than can be sold, because the first unsold unit bounds the price.
        let most = self.books[good].bids.len() + wanted + 1;
        let stock = |firm: u32| self.firms[firm as usize].stock;
        let mut makers: Vec<Order> = self
            .turns
            .iter()
            .filter(|&&firm| firm as usize % self.config.goods() == good && stock(firm) > 0)
            .map(|&firm| (self.asked(firm as usize), firm))
            .collect();
        // Stable, so that equal prices stay in this tick's order.
        makers.sort_by_key(|&(ask, _)| ask);
        let mut units = Vec::with_capacity(most);
        for equals in makers.chunk_by(|a, b| a.0 == b.0) {
            let largest = equals.iter().map(|&(_, firm)| stock(firm)).max();
            for unit in 0..largest.unwrap_or(0) {
                if units.len() >= most {
                    break;
                }
                units.extend(equals.iter().filter(|&&(_, firm)| stock(firm) > unit));
            }
        }
        units.truncate(most);
        units
    }

    /// Units of a good that firms want as materials, dearest first. At one price, one of each
    /// firm comes before the next of any.
    ///
    /// A firm wants what it needs to make a tenth more than this tick's crew, and at least one
    /// worker more, could make in the next tick, less what it holds. It bids a tenth above the
    /// last price of the good, but never more than what a unit of materials makes at the last
    /// price of its own product, as far as its cash and credit line reach. Without people, firms
    /// buy nothing.
    fn demand(&self, good: usize) -> Vec<Order> {
        let Some(industry) = self.config.industry.filter(|industry| industry.materials > 0) else {
            return Vec::new();
        };
        if self.agents.is_empty() {
            return Vec::new();
        }
        let (goods, rate) = (self.config.goods(), u128::from(industry.materials));
        let last = self.prices[good] + self.prices[good] / 10;
        // No more can be bought than people and the makers of the good can sell.
        let sellers = self.firms.iter().skip(good).step_by(goods);
        let stocks = sellers.map(|firm| firm.stock).sum::<u64>();
        let stocks = usize::try_from(stocks).unwrap_or(usize::MAX);
        let room = self.config.credit.map_or(0, |credit| self.room(credit));
        let mut makers: Vec<(u64, u32, u64)> = Vec::new();
        for &number in &self.turns {
            let product = number as usize % goods;
            let worth = u128::from(self.prices[product]) * u128::from(Government::WHOLE) / rate;
            let bid = u64::try_from(worth).unwrap_or(u64::MAX).min(last);
            if product == good || bid == 0 {
                continue;
            }
            let firm = &self.firms[number as usize];
            let crew = self.crews.get(number as usize).copied().unwrap_or(0);
            let needed = industry.needs(firm, crew, self.tick + 1);
            let price = self.prices[product];
            let line = self.config.credit.map_or(0, |credit| credit.line(firm, price, room));
            let units = needed.saturating_sub(firm.materials).min((firm.cash + line) / bid);
            if units > 0 {
                makers.push((bid, number, units));
            }
        }
        // Stable, so that equal prices stay in this tick's order.
        makers.sort_by_key(|&(bid, ..)| Reverse(bid));
        // One more than that, because the first unserved unit bounds the price.
        let most = self.agents.len().saturating_add(stocks).saturating_add(1);
        let mut wants = Vec::new();
        for equals in makers.chunk_by(|a, b| a.0 == b.0) {
            let largest = equals.iter().map(|&(.., units)| units).max().unwrap_or(0);
            for unit in 0..largest {
                if wants.len() >= most {
                    break;
                }
                let more = equals.iter().filter(|&&(.., units)| units > unit);
                wants.extend(more.map(|&(bid, number, _)| (bid, number)));
            }
        }
        wants.truncate(most);
        wants
    }

    /// Match the highest bids with the lowest asks. Equal prices go to the higher draw, and to
    /// agents before firms. Firms pay no sales tax on materials.
    fn auction(&mut self, market: Market, tax: u32, good: usize, flows: &mut Flows) {
        let wants = self.demand(good);
        let units = match self.config.industry {
            Some(_) => self.supply(good, wants.len()),
            None => Vec::new(),
        };
        let Self { agents, firms, order, books, matches, .. } = self;
        books[good].shortlist(&units, &wants);
        let [bids, asks] = &books[good].best;
        // Firms are numbered after the agents.
        let population = u32::try_from(agents.len()).expect("at most one agent per cell");
        let mut people = asks.iter().copied().peekable();
        let mut units = units.iter().map(|&(ask, firm)| (ask, population + firm)).peekable();
        let sellers = std::iter::from_fn(|| match (people.peek(), units.peek()) {
            (Some(person), Some(unit)) if person.0 <= unit.0 => people.next(),
            (Some(_), None) => people.next(),
            _ => units.next(),
        });
        let mut customers = bids.iter().copied().peekable();
        let mut wants = wants.iter().map(|&(bid, firm)| (bid, population + firm)).peekable();
        let buyers = std::iter::from_fn(|| match (customers.peek(), wants.peek()) {
            (Some(person), Some(want)) if person.0 >= want.0 => customers.next(),
            (Some(_), None) => customers.next(),
            _ => wants.next(),
        });
        let Some(clearing) = Self::cross(buyers, sellers, matches) else { return };
        books[good].guess = clearing;
        let is_assessed = self.config.government.is_some();
        for &((bid, buyer), (ask, seller)) in matches.iter() {
            let price = match market.auction {
                Auction::Uniform => clearing,
                Auction::Discriminatory => ask + (bid - ask) / 2,
            };
            let maker = seller.checked_sub(population).map(|firm| firm as usize);
            if let Some(firm) = buyer.checked_sub(population) {
                let firm = &mut firms[firm as usize];
                let loan = price.saturating_sub(firm.cash);
                firm.debt += loan;
                firm.cash = firm.cash + loan - price;
                firm.materials += 1;
                flows.money.lent += loan;
                if maker.is_some() {
                    flows.wholesale[good] += 1;
                } else {
                    flows.delivered[good] += 1;
                    flows.money.purchases += price;
                }
            } else {
                let duty = Government::share(price, tax);
                let agent = &mut agents[order[buyer as usize].1 as usize];
                agent.wealth[good] += 1;
                agent.cash -= price + duty;
                for book in books.iter_mut() {
                    book.outdate(buyer);
                }
                flows.money.sales_tax += duty;
                if maker.is_some() {
                    flows.supplied[good] += 1;
                    flows.money.takings += price;
                }
            }
            if let Some(firm) = maker {
                let firm = &mut firms[firm];
                firm.stock -= 1;
                firm.cash += price;
            } else {
                let agent = &mut agents[order[seller as usize].1 as usize];
                agent.wealth[good] -= 1;
                agent.earn(price, is_assessed);
                for book in books.iter_mut() {
                    book.outdate(seller);
                }
            }
            flows.sold[good] += 1;
            flows.revenue[good] += price;
        }
    }

    /// Match the best bids with the best asks while they cross. Gives the middle of the prices at
    /// which exactly these orders want to trade, or nothing if none do.
    pub(crate) fn cross(
        buyers: impl Iterator<Item = Order>,
        sellers: impl Iterator<Item = Order>,
        matches: &mut Vec<(Order, Order)>,
    ) -> Option<u64> {
        let (mut buyers, mut sellers) = (buyers.peekable(), sellers.peekable());
        matches.clear();
        while let (Some(&bid), Some(&ask)) = (buyers.peek(), sellers.peek())
            && bid.0 >= ask.0
        {
            matches.push((bid, ask));
            buyers.next();
            sellers.next();
        }
        let &(bid, ask) = matches.last()?;
        let low = buyers.peek().map_or(0, |order| order.0).max(ask.0);
        let high = sellers.peek().map_or(u64::MAX, |order| order.0).min(bid.0);
        assert!(low <= high, "a matched market clears");
        Some(low + (high - low) / 2)
    }

    /// Most money an agent parts with for one more unit.
    ///
    /// Money enters welfare like a good with metabolism `thrift`, so this is the buyer's side of
    /// barter: the rate of substitution after the purchase still covers the price. Deposits count
    /// as money, but only cash pays.
    fn outlay(agent: &Agent, good: usize, thrift: u32) -> u64 {
        let need = u128::from(agent.metabolism[good]);
        let after = u128::from(agent.wealth[good]) + 1;
        let most = need * u128::from(agent.money()) / (u128::from(thrift) * after + need);
        u64::try_from(most).expect("less than the agent's money").min(agent.cash)
    }

    /// Least money an agent takes for one unit, unless it needs all it has.
    fn ask(agent: &Agent, good: usize, thrift: u32) -> Option<u64> {
        let need = u128::from(agent.metabolism[good]);
        let kept = u128::from(agent.wealth[good]) - 1;
        let margin = (u128::from(thrift) * kept).checked_sub(need)?;
        // Without money, the rate after the sale rises with the price at most as fast as the price.
        if agent.money() == 0 {
            return Some(1);
        }
        let least = (margin > 0).then(|| (need * u128::from(agent.money())).div_ceil(margin))?;
        Some(u64::try_from(least).expect("a stock of money times a metabolism"))
    }

    /// A price raised by a share of itself, rounded up in the seller's favor.
    pub(crate) fn marked_up(ask: u64, markup: u32) -> u64 {
        // Wide divisions are slow, and most sellers follow the rule.
        if markup == 0 {
            return ask;
        }
        let whole = u128::from(Government::WHOLE);
        let price = (u128::from(ask) * (whole + u128::from(markup))).div_ceil(whole);
        u64::try_from(price).expect("about a hundred times a stock of money times a metabolism")
    }

    /// Highest price that with its tax stays within an outlay.
    fn before_tax(outlay: u64, tax: u32) -> u64 {
        if tax == 0 {
            return outlay;
        }
        let whole = u128::from(Government::WHOLE);
        let price = ((u128::from(outlay) + 1) * whole).div_ceil(whole + u128::from(tax)) - 1;
        u64::try_from(price).expect("at most the outlay")
    }
}
