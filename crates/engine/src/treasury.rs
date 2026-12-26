use std::cmp::Ordering;

use tracing::instrument;

use crate::{Agent, Flows, Franchise, Government, Simulation, Vote};

impl Simulation {
    /// Vote, assess income, then cash, then keep the promised transfer as far as the treasury reaches.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn govern(&mut self, flows: &mut Flows) {
        let government = self.config.government.as_mut().expect("a government governs");
        if let Some(vote) = government.vote {
            let rate = government.income_tax.first().map_or(0, |bracket| bracket[1]);
            government.income_tax = vec![[0, Self::elect(vote, rate, &self.agents)]];
        }
        let government = &*government;
        let money = &mut flows.money;
        for agent in &mut self.agents {
            let due = government.income_due(std::mem::take(&mut agent.income));
            agent.raise(due, money);
            let paid = due.min(agent.cash);
            agent.cash -= paid;
            money.income_tax += paid;
            money.uncollected += due - paid;
            let levy = Government::share(agent.money(), government.wealth_tax);
            agent.raise(levy, money);
            agent.cash -= levy;
            money.wealth_tax += levy;
        }
        self.treasury += money.income_tax + money.wealth_tax;

        let is_eligible =
            |agent: &Agent| government.below.is_none_or(|limit| agent.money() < limit.into());
        let eligible = self.agents.iter().filter(|agent| is_eligible(agent)).count() as u64;
        if eligible == 0 {
            return;
        }
        let promised = eligible * u64::from(government.transfer);
        money.issued = promised.saturating_sub(self.treasury).min(government.mint.into());
        self.treasury += money.issued;
        // Everyone is cut alike. What does not divide stays in the treasury.
        let each = u64::from(government.transfer).min(self.treasury / eligible);
        for agent in self.agents.iter_mut().filter(|agent| is_eligible(agent)) {
            agent.cash += each;
        }
        money.transferred = eligible * each;
        money.shortfall = promised - money.transferred;
        self.treasury -= money.transferred;
    }

    /// Move the rate one step to where more votes are. A tie leaves it.
    fn elect(vote: Vote, rate: u32, agents: &[Agent]) -> u32 {
        let total: u128 = agents.iter().map(|agent| u128::from(agent.income)).sum();
        let (mut higher, mut lower) = (0, 0);
        for agent in agents {
            let weight = match vote.by {
                Franchise::Person => 1,
                Franchise::Cash => agent.money(),
            };
            match (u128::from(agent.income) * agents.len() as u128).cmp(&total) {
                Ordering::Less => higher += weight,
                Ordering::Greater => lower += weight,
                Ordering::Equal => {}
            }
        }
        match higher.cmp(&lower) {
            Ordering::Less => rate.saturating_sub(vote.step),
            Ordering::Greater => (rate + vote.step).min(Government::WHOLE),
            Ordering::Equal => rate,
        }
    }
}
