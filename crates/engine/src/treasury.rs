use tracing::instrument;

use crate::{Flows, Government, Simulation};

impl Simulation {
    /// Assess income, then cash, then keep the promised transfer as far as the treasury reaches.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn govern(&mut self, flows: &mut Flows) {
        let government = self.config.government.as_ref().expect("a government governs");
        let money = &mut flows.money;
        for agent in &mut self.agents {
            let due = government.income_due(std::mem::take(&mut agent.income));
            let paid = due.min(agent.cash);
            agent.cash -= paid;
            money.income_tax += paid;
            money.uncollected += due - paid;
            let levy = Government::share(agent.cash, government.wealth_tax);
            agent.cash -= levy;
            money.wealth_tax += levy;
        }
        self.treasury += money.income_tax + money.wealth_tax;

        let is_eligible = |cash: u64| government.below.is_none_or(|limit| cash < limit.into());
        let eligible = self.agents.iter().filter(|agent| is_eligible(agent.cash)).count() as u64;
        if eligible == 0 {
            return;
        }
        let promised = eligible * u64::from(government.transfer);
        money.issued = promised.saturating_sub(self.treasury).min(government.mint.into());
        self.treasury += money.issued;
        // Everyone is cut alike. What does not divide stays in the treasury.
        let each = u64::from(government.transfer).min(self.treasury / eligible);
        for agent in self.agents.iter_mut().filter(|agent| is_eligible(agent.cash)) {
            agent.cash += each;
        }
        money.transferred = eligible * each;
        money.shortfall = promised - money.transferred;
        self.treasury -= money.transferred;
    }
}
