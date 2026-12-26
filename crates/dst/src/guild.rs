use std::collections::{BTreeMap, BTreeSet};

use sugarscape_engine::{Agent, Config, Credit, Firm, Flows, Industry, Purpose, Simulation};

use crate::Oracle;

/// Firms and the bank: every worker, unit, and loan one at a time.
impl Oracle {
    /// Fill jobs one by one, produce, and return who has one.
    pub(crate) fn hire(
        &mut self,
        industry: Industry,
        engine: &Simulation,
        flows: &mut Flows,
    ) -> BTreeSet<u32> {
        let mut asks = BTreeMap::new();
        for agent in self.agents.values() {
            if let Some(wage) = self.least_wage(agent, engine) {
                let draw = engine.draw(Purpose::Labor, agent.id);
                asks.insert((wage, (u64::MAX - draw, u32::MAX - agent.id)), agent.id);
            }
        }
        self.seekers = asks.keys().map(|key| key.0).collect();
        let is_open = |number: &u32| self.firms[*number as usize].owner.is_some();
        let numbers = 0..u32::try_from(self.firms.len()).expect("few firms");
        let open: Vec<u32> = numbers.filter(is_open).collect();
        let mut bids = BTreeMap::new();
        for &number in &open {
            let firm = self.firms[number as usize];
            let price = self.prices[self.product(number as usize)];
            let credit = self.borrowable(number as usize);
            // Output beyond what the materials make is worth nothing.
            let cap = match industry.materials {
                0 => u128::MAX,
                rate => u128::from(firm.materials) * 10_000 / u128::from(rate) * 100_000_000,
            };
            // A unit's worth to the firm is what is left of its price once its materials are paid.
            let input = self.prices[self.goods.len() - 1 - self.product(number as usize)];
            let added = price.saturating_sub(input * u64::from(industry.materials) / 10_000);
            let mut offers: Vec<u64> = Vec::new();
            // One more than there are, because a firm left wanting someone raises the wage.
            for crew in 1..=asks.len() as u64 + 1 {
                let [with, without] =
                    [crew, crew - 1].map(|crew| self.output(industry, crew, firm.capital).min(cap));
                let worth = u128::from(added) * (with - without) / 100_000_000;
                let worth = u64::try_from(worth).expect("small worlds");
                offers.push(worth.min((firm.cash + credit) / crew));
                let lowest = offers.iter().copied().min().expect("an offer");
                if lowest == 0 {
                    break;
                }
                let draw = engine.draw(Purpose::Industry, number);
                bids.insert((lowest, (draw, number, u64::MAX - crew)), number);
            }
        }
        let mut employed = BTreeSet::new();
        let mut crews = vec![0; self.firms.len()];
        if let Some((jobs, wage)) = Self::cross(bids, asks) {
            for (offered, number, asked, id) in jobs {
                assert!(asked <= wage && wage <= offered, "a job hurt someone");
                let firm = &mut self.firms[number as usize];
                if firm.cash < wage {
                    let loan = wage - firm.cash;
                    firm.debt += loan;
                    firm.cash += loan;
                    flows.money.lent += loan;
                }
                firm.cash -= wage;
                self.pay(id, wage);
                flows.money.wages += wage;
                flows.employed += 1;
                crews[number as usize] += 1;
                assert!(employed.insert(id), "two jobs");
            }
        }
        self.crews.clone_from(&crews);
        for (number, crew) in crews.into_iter().enumerate() {
            self.make(industry, number, crew, flows);
        }
        employed
    }

    /// The harvest an agent gives up, in money, by trying every wage.
    fn least_wage(&self, agent: &Agent, engine: &Simulation) -> Option<u64> {
        let action = self.actions.get(&agent.id).copied().unwrap_or_default();
        let hungry = |&good: &usize| agent.wealth[good] < u64::from(agent.metabolism[good]) + 1;
        if action.path.is_some() || self.goods.iter().any(hungry) {
            return None;
        }
        let occupied = self.agents.values().map(|agent| agent.position).collect();
        let site = self.choose(agent, &occupied, engine) as usize;
        let thrift = action.thrift.or(self.config.market.map(|market| market.thrift));
        let mut least = 0;
        for &good in &self.goods {
            let gain = u64::from(agent.metabolism[good])
                * u64::from(self.land[good][site])
                * (agent.cash + agent.deposit);
            let falls_short =
                |wage: u64| wage * u64::from(thrift.expect("a market")) * agent.wealth[good] < gain;
            least += if gain == 0 { 0 } else { Self::last(gain, falls_short) + 1 };
        }
        let least = least.max(1);
        let markup = u64::from(action.markup.unwrap_or(0));
        let is_low = |wage: u64| wage < least || (wage - least) * 10_000 < least * markup;
        Some(Self::last(least * 200, is_low) + 1)
    }

    /// Output in parts of a hundred-millionth, as the largest number whose square fits.
    pub(crate) fn output(&self, industry: Industry, crew: u64, capital: u64) -> u128 {
        let root = |square: u128| {
            let (mut low, mut high) = (0_u128, 1 << 60);
            while high - low > 1 {
                let middle = u128::midpoint(low, high);
                if middle * middle <= square { low = middle } else { high = middle }
            }
            low
        };
        let machines =
            if self.tick < industry.arrival { 0 } else { u128::from(industry.automation) };
        let work = u128::from(crew) * 10_000 + machines * u128::from(capital);
        let productivity = u128::from(industry.productivity);
        root(root(u128::from(capital) * 100_000_000) * work * productivity * productivity)
    }

    /// What an open firm can still borrow: its equal part of the loans the bank's money supports
    /// that nobody owes yet, and no more than its pledged capital at its last price.
    pub(crate) fn borrowable(&self, number: usize) -> u64 {
        let Some(credit) = self.config.credit else { return 0 };
        let open = self.firms.iter().filter(|firm| firm.owner.is_some()).count() as u64;
        let owed: u64 = self.firms.iter().map(|firm| firm.debt).sum();
        let supported = self.bank.vault.min(credit.reserve.into()) * u64::from(credit.leverage);
        let room = supported.saturating_sub(owed) / open;
        let firm = self.firms[number];
        let price = self.prices[self.product(number)];
        let pledge = u128::from(firm.capital * price) * u128::from(credit.collateral);
        let pledge = u64::try_from(pledge / 10_000).expect("small worlds");
        room.min(pledge.saturating_sub(firm.debt))
    }

    fn make(&mut self, industry: Industry, number: usize, crew: u64, flows: &mut Flows) {
        let good = self.product(number);
        let mut firm = self.firms[number];
        let made = self.output(industry, crew, firm.capital) / 100_000_000;
        let mut made = u64::try_from(made).expect("small worlds");
        if industry.materials > 0 {
            // Each unit uses up part of a unit of materials, and the firm loses any part left.
            let needed = |made: u64| (made * u64::from(industry.materials)).div_ceil(10_000);
            while needed(made) > firm.materials {
                made -= 1;
            }
            firm.materials -= needed(made);
            flows.used[1 - good] += needed(made);
        }
        flows.produced[good] += made;
        firm.stock += made;
        let left = firm.capital - Self::percent(firm.capital, industry.depreciation);
        flows.worn += firm.capital - left;

        let growth = if left < 10 { 1 } else { left / 10 };
        let step = (firm.capital - left + growth).min(firm.stock).min((1 << 24) - left);
        let more = self.output(industry, crew, left + step) - self.output(industry, crew, left);
        // Compare what a unit adds per tick with what it costs per tick, both in full precision.
        let rate = industry.depreciation + self.config.credit.map_or(0, |c| c.interest);
        firm.capital = left;
        if more * 10_000 >= u128::from(step) * u128::from(rate) * 100_000_000 {
            firm.capital += step;
            firm.stock -= step;
            flows.invested[good] += step;
        }
        if industry.patience > 0 && firm.owner.is_some() {
            let has_grown = firm.capital > self.firms[number].capital;
            firm.idle = if has_grown { 0 } else { firm.idle + 1 };
        }
        self.firms[number] = firm;
    }

    /// Close every firm's day, then the bank's.
    pub(crate) fn settle(&mut self, industry: Industry, engine: &Simulation, flows: &mut Flows) {
        for number in 0..self.firms.len() {
            let mut firm = self.firms[number];
            if firm.owner.is_none() {
                continue;
            }
            let rate = self.config.credit.map_or(0, |credit| credit.interest);
            let due = (firm.debt * u64::from(rate)).div_ceil(10_000);
            if due > firm.cash {
                let loss = firm.debt - firm.cash;
                flows.money.repaid += firm.cash;
                flows.money.defaulted += loss;
                flows.bankruptcies += 1;
                let covered = loss.min(self.bank.vault);
                flows.money.covered += covered;
                self.bank.vault -= covered;
                self.bank.deficit += loss - covered;
                (firm.cash, firm.debt) = (0, 0);
                firm.owner = self.winner(number, engine);
                self.firms[number] = firm;
                self.retire(industry, number, flows);
                continue;
            }
            firm.cash -= due;
            flows.money.interest += due;
            let covered = due.min(self.bank.deficit);
            flows.money.covered += covered;
            self.bank.deficit -= covered;
            self.bank.vault += due - covered;
            // Every unit above the float goes to the bank while anything is owed.
            while firm.cash > industry.cash.into() && firm.debt > 0 {
                firm.cash -= 1;
                firm.debt -= 1;
                flows.money.repaid += 1;
            }
            let profit = firm.cash.saturating_sub(industry.cash.into());
            firm.cash -= profit;
            flows.money.dividends += profit;
            self.pay(firm.owner.expect("an owner"), profit);
            if profit > 0 {
                firm.idle = 0;
            }
            self.firms[number] = firm;
            self.retire(industry, number, flows);
        }
        if let Some(credit) = self.config.credit.filter(|credit| credit.saving > 0) {
            self.pay_depositors(credit, flows);
        }
        if let Some(Credit { reserve, .. }) = self.config.credit {
            let everyone: Vec<u32> = self.agents.keys().copied().collect();
            let people = everyone.len() as u64;
            while self.bank.vault >= u64::from(reserve) + people {
                self.bank.vault -= people;
                flows.money.distributed += people;
                for &id in &everyone {
                    self.pay(id, 1);
                }
            }
        }
        if let Some(credit) = self.config.credit.filter(|credit| credit.saving > 0) {
            self.rebalance(credit, flows);
        }
    }

    /// Interest on deposits from the vault above the reserve, cut alike for everyone if it falls
    /// short.
    fn pay_depositors(&mut self, credit: Credit, flows: &mut Flows) {
        let is_assessed = self.config.government.is_some();
        let rate = u64::from(credit.deposit_rate);
        let owed: BTreeMap<u32, u64> =
            self.agents.values().map(|a| (a.id, a.deposit * rate / 10_000)).collect();
        let total: u64 = owed.values().sum();
        let vault = self.bank.vault.saturating_sub(credit.reserve.into());
        for (id, due) in owed {
            // The largest payment whose share of the vault is no more than the share owed.
            let paid = if total <= vault {
                due
            } else {
                Self::last(due, |paid| paid * total <= due * vault)
            };
            let agent = self.agents.get_mut(&id).expect("alive");
            agent.deposit += paid;
            if is_assessed {
                agent.income += paid;
            }
            self.bank.vault -= paid;
            flows.money.deposit_interest += paid;
            flows.money.unpaid += due - paid;
        }
    }

    /// Each saver keeps the largest deposit within their share of their money.
    fn rebalance(&mut self, credit: Credit, flows: &mut Flows) {
        for agent in self.agents.values_mut() {
            let money = agent.cash + agent.deposit;
            let kept = Self::last(money, |kept| kept * 10_000 <= money * u64::from(credit.saving));
            if kept > agent.deposit {
                flows.money.deposited += kept - agent.deposit;
            } else {
                flows.money.withdrawn += agent.deposit - kept;
            }
            (agent.cash, agent.deposit) = (money - kept, kept);
        }
    }

    /// Wind a firm up if it has neither paid its owner nor grown for as many ticks as an owner waits.
    fn retire(&mut self, industry: Industry, number: usize, flows: &mut Flows) {
        let mut firm = self.firms[number];
        if industry.patience == 0 || firm.idle != industry.patience {
            return;
        }
        while firm.cash > 0 && firm.debt > 0 {
            firm.cash -= 1;
            firm.debt -= 1;
            flows.money.repaid += 1;
        }
        if firm.debt > 0 {
            flows.bankruptcies += 1;
            flows.money.defaulted += firm.debt;
            let covered = firm.debt.min(self.bank.vault);
            flows.money.covered += covered;
            self.bank.vault -= covered;
            self.bank.deficit += firm.debt - covered;
        }
        let good = self.product(number);
        let owner = self.agents.get_mut(&firm.owner.expect("an owner")).expect("alive");
        owner.cash += firm.cash;
        owner.wealth[good] += firm.stock;
        flows.money.refunded += firm.cash;
        flows.refunded[good] += firm.stock;
        if firm.materials > 0 {
            owner.wealth[1 - good] += firm.materials;
            flows.returned[1 - good] += firm.materials;
        }
        flows.scrapped += firm.capital;
        flows.closed += 1;
        self.firms[number] = Firm {
            owner: None,
            cash: 0,
            stock: 0,
            materials: 0,
            capital: 0,
            debt: 0,
            ask: 0,
            idle: 0,
        };
    }

    /// Let people open firms for each good if one promises to return its capital in time.
    pub(crate) fn launch(&mut self, industry: Industry, engine: &Simulation, flows: &mut Flows) {
        for good in self.goods.clone() {
            let price = self.prices[good];
            if industry.patience == 0 || price == 0 || !self.promises(industry, good, flows) {
                continue;
            }
            let capital = u64::from(industry.capital);
            let mut lots: Vec<(u64, u32)> = self
                .agents
                .values()
                .filter(|agent| {
                    let left = agent.wealth[good].checked_sub(capital);
                    let is_fed = left.is_some_and(|left| left > agent.metabolism[good].into());
                    is_fed && agent.cash + agent.deposit >= industry.cash.into()
                })
                .map(|agent| (engine.draw(Purpose::Founding, agent.id), agent.id))
                .collect();
            lots.sort_unstable();
            for _ in 0..industry.entrants {
                let Some((_, id)) = lots.pop() else { break };
                let mut number = good;
                while self.firms.get(number).is_some_and(|firm| firm.owner.is_some()) {
                    number += self.goods.len();
                }
                if number >= Config::FIRMS_MAX as usize {
                    break;
                }
                let founder = self.agents.get_mut(&id).expect("alive");
                Self::spend(founder, industry.cash.into(), flows);
                founder.wealth[good] -= capital;
                flows.money.staked += u64::from(industry.cash);
                flows.staked[good] += capital;
                flows.founded += 1;
                let closed = Firm {
                    owner: None,
                    cash: 0,
                    stock: 0,
                    materials: 0,
                    capital: 0,
                    debt: 0,
                    ask: 0,
                    idle: 0,
                };
                while self.firms.len() <= number {
                    self.firms.push(closed);
                }
                let cash = industry.cash.into();
                self.firms[number] = Firm { owner: Some(id), cash, capital, ..closed };
            }
        }
    }

    /// Whether the profit of the best affordable crew, over an owner's patience, covers what a
    /// new firm's capital costs. Counted in hundred-millionths of money.
    fn promises(&self, industry: Industry, good: usize, flows: &Flows) -> bool {
        let price = self.prices[good];
        // What a unit adds once its materials are paid for at their last price.
        let input = self.prices[self.goods.len() - 1 - good];
        let materials = input * u64::from(industry.materials) / 10_000;
        let added = price.saturating_sub(materials);
        // Without a wage, whoever looked for work and asked least would set it.
        let wage = if flows.employed > 0 {
            flows.money.wages / u64::from(flows.employed)
        } else {
            self.seekers.first().copied().unwrap_or(0)
        };
        let capital = u64::from(industry.capital);
        let value = |crew: u64| u128::from(added) * self.output(industry, crew, capital);
        let is_worth = |&crew: &u64| {
            let gain = u128::from(added)
                * (self.output(industry, crew, capital) - self.output(industry, crew - 1, capital));
            gain >= u128::from(wage) * 100_000_000 && crew * wage <= industry.cash.into()
        };
        let crew = (1..=self.seekers.len() as u64).take_while(is_worth).last().unwrap_or(0);
        let worn = Self::percent(capital, industry.depreciation);
        let cost = 100_000_000 * u128::from(wage * crew + price * worn);
        value(crew) >= cost
            && (value(crew) - cost) * u128::from(industry.patience)
                >= 100_000_000 * u128::from(price * capital)
    }

    /// Find new owners for the firms of the dead.
    pub(crate) fn inherit_firms(&mut self, engine: &Simulation) {
        for number in 0..self.firms.len() {
            let Some(owner) = self.firms[number].owner else { continue };
            if self.agents.contains_key(&owner) {
                continue;
            }
            let is_heir = |agent: &&Agent| {
                self.config.inheritance
                    && agent.origin.is_some_and(|origin| origin.parents.contains(&owner))
            };
            let heir = self.agents.values().find(is_heir).map(|agent| agent.id);
            self.firms[number].owner = heir.or_else(|| self.winner(number, engine));
        }
    }

    /// Whoever's equal part of the range of draws contains the draw.
    fn winner(&self, number: usize, engine: &Simulation) -> Option<u32> {
        let number = u32::try_from(number).expect("few firms");
        let draw = u128::from(engine.draw(Purpose::Succession, number));
        let people = self.agents.len() as u128;
        (1..).zip(self.agents.keys()).find(|&(rank, _)| draw * people < rank << 64).map(|w| *w.1)
    }

    pub(crate) fn product(&self, number: usize) -> usize {
        usize::from(self.goods.len() == 2 && !number.is_multiple_of(2))
    }

    fn pay(&mut self, id: u32, amount: u64) {
        let agent = self.agents.get_mut(&id).expect("alive");
        agent.cash += amount;
        if self.config.government.is_some() {
            agent.income += amount;
        }
    }
}
