use crate::simulation::OCCUPIED;
use crate::{Agent, Config, Error, Government, Simulation};

/// What an agent decides for one tick. Whatever it leaves open follows the built-in rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Action {
    /// Where to go: `HOME`, or `1 + 4 * (distance - 1) + direction` with directions west, east,
    /// north, and south. The rule takes the most valuable cell in sight, or a job. An agent with
    /// a path does not look for work.
    pub path: Option<u32>,
    /// Weight of money in this tick's auctions of goods and labor. The rule takes the market's.
    pub thrift: Option<u32>,
    /// What to demand on a sale, and for a day's work, beyond the least acceptable price, in basis points of it. The rule
    /// demands nothing more. A seller whose income is taxed has a reason to.
    pub markup: Option<u32>,
}

impl Action {
    /// The path of an agent that stays.
    pub const HOME: u32 = 0;
    /// Highest markup, about a hundredfold: enough to stop selling.
    pub const MARKUP_MAX: u32 = 1 << 20;

    /// Check what does not depend on where the agent stands.
    ///
    /// # Errors
    ///
    /// Refuses terms of trade outside the limits, or in a world without a market.
    pub fn check_terms(self, config: &Config) -> Result<(), Error> {
        if config.market.is_none() && (self.thrift.is_some() || self.markup.is_some()) {
            return Err(Error::Step("terms of trade need a market"));
        }
        if self.thrift.is_some_and(|thrift| !(1..=Config::CAPACITY_MAX).contains(&thrift)) {
            return Err(Error::Step("thrift out of range"));
        }
        if self.markup.is_some_and(|markup| markup > Self::MARKUP_MAX) {
            return Err(Error::Step("markup out of range"));
        }
        Ok(())
    }
}

impl Simulation {
    /// Every path in an agent's sight, the cell it leads to, and whether the agent may take it:
    /// home first, then ray by ray. Others may still win the same cell.
    pub fn view(&self, agent: &Agent) -> impl Iterator<Item = (u32, u32, bool)> {
        std::iter::once((Action::HOME, agent.position, true)).chain(
            self.config.sight(agent.position, agent.vision).map(|(direction, distance, site)| {
                let is_free = self.sites[site as usize] != OCCUPIED;
                (1 + 4 * (distance - 1) + direction, site, is_free)
            }),
        )
    }

    /// The cell a path leads to, if the agent may take it.
    pub(crate) fn destination(&self, agent: &Agent, path: u32) -> Option<u32> {
        self.view(agent)
            .find(|&(open, _, is_free)| open == path && is_free)
            .map(|(_, site, _)| site)
    }

    pub(crate) fn check_actions(&self, actions: &[Action]) -> Result<(), Error> {
        if !actions.is_empty() && actions.len() != self.agents.len() {
            return Err(Error::Step("give one action per living agent, or none"));
        }
        for (agent, action) in self.agents.iter().zip(actions) {
            if action.path.is_some_and(|path| self.destination(agent, path).is_none()) {
                return Err(Error::Step("an agent cannot go there"));
            }
            action.check_terms(&self.config)?;
        }
        Ok(())
    }

    /// Replace the government's rates and promises from the coming tick on.
    ///
    /// # Errors
    ///
    /// Refuses a policy outside the limits, a world without a government, and a change to the
    /// period, the mint, or the vote, which bind the government.
    pub fn enact(&mut self, policy: Government) -> Result<(), Error> {
        Config::validate_government(&policy)?;
        let government = self.config.government.as_mut();
        let government = government.ok_or(Error::Step("there is no government"))?;
        let bounds = |policy: &Government| (policy.period, policy.mint, policy.vote);
        if bounds(&policy) != bounds(government) {
            return Err(Error::Step("a policy cannot change the period, the mint, or the vote"));
        }
        *government = policy;
        Ok(())
    }
}
