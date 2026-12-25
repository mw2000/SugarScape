use serde::Deserialize;
use sugarscape_engine::Agent;

use crate::world::real;

/// What one tick is worth to an agent.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Reward {
    /// One for being alive.
    Survival,
    /// Logarithm of welfare while alive.
    Utility,
    /// Change in goods held. Dying loses them all.
    Wealth,
}

impl Reward {
    /// Reward of an agent for a tick, given its state before and, if it survived, after.
    pub(crate) fn of(self, before: &Agent, after: Option<&Agent>) -> f32 {
        let goods = |agent: &Agent| agent.wealth.iter().sum::<u64>();
        match (self, after) {
            (Self::Survival, Some(_)) => 1.0,
            (Self::Utility, Some(agent)) => {
                // The living hold at least one unit of each good, so this is never negative.
                let part = |good: usize| {
                    let need = real(agent.metabolism[good].into());
                    if need > 0.0 { need * real(agent.wealth[good]).ln() } else { 0.0 }
                };
                (part(0) + part(1)) / real(agent.metabolism.iter().map(|&m| u64::from(m)).sum())
            }
            (Self::Survival | Self::Utility, None) => 0.0,
            (Self::Wealth, after) => {
                let (old, new) = (goods(before), after.map_or(0, goods));
                if new >= old { real(new - old) } else { -real(old - new) }
            }
        }
    }
}
