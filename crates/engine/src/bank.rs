use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::{Agent, Config, Firm, Flows, Government, Industry, Money, Simulation};

/// A bank that lends to firms by creating money. Rates are in basis points.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Credit {
    /// Money of its own that the bank starts with, and keeps before it pays the public.
    pub reserve: u32,
    /// Most loans per unit of its own money.
    pub leverage: u32,
    /// Charged on debt per tick.
    pub interest: u32,
    /// Share of the market value of its capital that a firm can owe.
    pub collateral: u32,
    /// Share of their money that people keep on deposit. Zero means nobody deposits.
    pub saving: u32,
    /// Paid on deposits per tick, out of the bank's own money.
    pub deposit_rate: u32,
}

impl Default for Credit {
    fn default() -> Self {
        Self {
            reserve: 100_000,
            leverage: 4,
            interest: 50,
            collateral: 5_000,
            saving: 0,
            deposit_rate: 0,
        }
    }
}

impl Credit {
    /// What one firm can borrow now, given its part of what the bank can lend.
    pub(crate) fn line(&self, firm: &Firm, price: u64, room: u64) -> u64 {
        let value = u128::from(firm.capital) * u128::from(price) * u128::from(self.collateral)
            / u128::from(Government::WHOLE);
        let line = value.saturating_sub(firm.debt.into()).min(room.into());
        u64::try_from(line).expect("no more than the room")
    }

    /// Most loans and uncovered losses the bank can ever have together, whatever leverage an
    /// intervention gives it.
    pub(crate) fn limit(&self) -> u64 {
        u64::from(self.reserve) * u64::from(Config::LEVERAGE_MAX)
    }
}

/// The bank's own account. At most one of its two sides is above zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bank {
    /// Money of its own.
    pub vault: u64,
    /// Losses it could not cover. It lends nothing until interest has made them good.
    pub deficit: u64,
}

impl Bank {
    /// Loans its own money supports.
    pub(crate) fn capacity(self, credit: Credit) -> u64 {
        self.vault.min(credit.reserve.into()) * u64::from(credit.leverage)
    }

    /// Take a firm's money for its debt, and bear what is missing.
    fn write_off(&mut self, firm: &mut Firm, money: &mut Money) {
        let repaid = firm.cash.min(firm.debt);
        let loss = firm.debt - repaid;
        firm.cash -= repaid;
        firm.debt = 0;
        money.repaid += repaid;
        money.defaulted += loss;
        self.deficit += loss;
        self.cover(money);
    }

    /// Destroy money against earlier losses as far as the vault reaches.
    fn cover(&mut self, money: &mut Money) {
        let covered = self.vault.min(self.deficit);
        self.vault -= covered;
        self.deficit -= covered;
        money.covered += covered;
    }
}

impl Agent {
    /// Receive money that counts as income where there is a government to ask.
    pub(crate) fn earn(&mut self, amount: u64, is_assessed: bool) {
        self.cash += amount;
        if is_assessed {
            self.income += amount;
        }
    }

    /// Withdraw what cash lacks for a payment, as far as the deposit reaches.
    pub(crate) fn raise(&mut self, amount: u64, money: &mut Money) {
        let withdrawn = amount.saturating_sub(self.cash).min(self.deposit);
        self.deposit -= withdrawn;
        self.cash += withdrawn;
        money.withdrawn += withdrawn;
    }
}

impl Simulation {
    /// Every open firm's equal part of what the bank can still lend.
    pub(crate) fn room(&self, credit: Credit) -> u64 {
        let loans = self.firms.iter().map(|firm| firm.debt).sum::<u64>();
        let room = self.bank.capacity(credit).saturating_sub(loans);
        room.checked_div(self.turns.len() as u64).unwrap_or(0)
    }

    /// Firms pay interest, then debt, then their owners. The bank pays interest on deposits, then
    /// the public, and savers bring their deposits to their share of their money.
    ///
    /// A firm that cannot pay interest is bankrupt: the bank takes its money and writes the rest
    /// of the debt off, and the firm goes on without either under an owner chosen by lot. Owners
    /// close firms that have neither paid them nor grown for too long.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn reckon(&mut self, industry: Industry, flows: &mut Flows) {
        let is_assessed = self.config.government.is_some();
        let rate = self.config.credit.map_or(0, |credit| credit.interest);
        for number in 0..self.firms.len() {
            if self.firms[number].owner.is_none() {
                continue;
            }
            let heir = self.lot(number);
            let (firm, bank, money) = (&mut self.firms[number], &mut self.bank, &mut flows.money);
            let whole = u128::from(Government::WHOLE);
            let interest = (u128::from(firm.debt) * u128::from(rate)).div_ceil(whole);
            let interest = u64::try_from(interest).expect("a rate is at most the whole");
            if firm.cash < interest {
                firm.owner = heir;
                bank.write_off(firm, money);
                flows.bankruptcies += 1;
                self.close(number, industry, flows);
                continue;
            }
            bank.vault += interest;
            bank.cover(money);
            let surplus = (firm.cash - interest).saturating_sub(industry.cash.into());
            let repaid = surplus.min(firm.debt);
            let dividend = surplus - repaid;
            firm.cash -= interest + surplus;
            firm.debt -= repaid;
            money.interest += interest;
            money.repaid += repaid;
            money.dividends += dividend;
            if dividend > 0 {
                let owner = firm.owner.expect("someone is alive");
                let slot = self.agents.binary_search_by_key(&owner, |agent| agent.id);
                self.agents[slot.expect("owners are alive")].earn(dividend, is_assessed);
                firm.idle = 0;
            }
            self.close(number, industry, flows);
        }
        if let Some(credit) = self.config.credit.filter(|credit| credit.saving > 0) {
            self.remunerate(credit, &mut flows.money);
        }
        let reserve = self.config.credit.map_or(0, |credit| credit.reserve);
        let people = self.agents.len() as u64;
        // What does not divide stays in the vault.
        let each = self.bank.vault.saturating_sub(reserve.into()) / people;
        for agent in &mut self.agents {
            agent.earn(each, is_assessed);
        }
        self.bank.vault -= each * people;
        flows.money.distributed = each * people;
        if let Some(credit) = self.config.credit.filter(|credit| credit.saving > 0) {
            let money = &mut flows.money;
            for agent in &mut self.agents {
                let target = Government::share(agent.money(), credit.saving);
                let (more, less) = (
                    target.saturating_sub(agent.deposit),
                    agent.deposit - target.min(agent.deposit),
                );
                agent.deposit = target;
                agent.cash = agent.cash + less - more;
                money.deposited += more;
                money.withdrawn += less;
            }
        }
    }

    /// Pay interest on every deposit from what the vault holds above the reserve. If that falls
    /// short, everyone gets the same share of what is due, rounded down, and the rest is unpaid.
    fn remunerate(&mut self, credit: Credit, money: &mut Money) {
        let is_assessed = self.config.government.is_some();
        let due = |agent: &Agent| Government::share(agent.deposit, credit.deposit_rate);
        let owed: u64 = self.agents.iter().map(due).sum();
        let vault = self.bank.vault.saturating_sub(credit.reserve.into());
        for agent in &mut self.agents {
            let paid = if owed <= vault {
                due(agent)
            } else {
                let part = u128::from(due(agent)) * u128::from(vault) / u128::from(owed);
                u64::try_from(part).expect("a part of the vault")
            };
            agent.deposit += paid;
            if is_assessed {
                agent.income += paid;
            }
            money.deposit_interest += paid;
        }
        self.bank.vault -= money.deposit_interest;
        money.unpaid = owed - money.deposit_interest;
    }

    /// Close a firm whose owner has lost patience. Cash goes to the bank as far as the firm is in
    /// debt. The owner gets the rest, the unsold goods, and the materials; the capital is of no use
    /// to anyone.
    fn close(&mut self, number: usize, industry: Industry, flows: &mut Flows) {
        let firm = &mut self.firms[number];
        if industry.patience == 0 || firm.idle < industry.patience {
            return;
        }
        if firm.debt > firm.cash {
            flows.bankruptcies += 1;
        }
        self.bank.write_off(firm, &mut flows.money);
        let Firm { owner, cash, stock, materials, capital, .. } = std::mem::take(firm);
        let owner = owner.expect("an open firm has an owner");
        let slot = self.agents.binary_search_by_key(&owner, |agent| agent.id);
        let owner = &mut self.agents[slot.expect("owners are alive")];
        let goods = self.config.goods();
        let (good, input) = (number % goods, (number + 1) % goods);
        owner.cash += cash;
        owner.wealth[good] += stock;
        owner.wealth[input] += materials;
        flows.money.refunded += cash;
        flows.refunded[good] += stock;
        flows.returned[input] += materials;
        flows.scrapped += capital;
        flows.closed += 1;
    }
}
