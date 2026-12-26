use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::{Config, Error, Flows, Government, Simulation};

/// A change to a running world between two ticks. Each one changes a setting that the state does
/// not depend on, or a stock with a named sink, so a world that takes it is a world the engine
/// could have reached. Everything else in `Config` is structural: it shapes the world from its
/// founding, and a different value needs a new world. `ties` could change without harm to the
/// state, but it is a rule of the model and not of the economy, so it stays fixed too.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Intervention {
    /// Replace the government's rates and transfers. The period, the mint, and any vote bind it.
    Policy(Government),
    /// Let living children inherit estates, or destroy them.
    Inheritance(bool),
    /// Units of each good regrown per cell and tick, up to the cell's capacity.
    Regrowth(u32),
    /// Most barter deals a pair of neighbors makes per tick. Zero forbids barter.
    Trade(u32),
    /// Output per tick of one worker with one unit of capital.
    Productivity(u32),
    /// Work that a unit of capital does by itself, as a share of a worker's, from `arrival` on.
    Automation(u32),
    /// Most firms per good that open in a tick, where owners can open and close them.
    Entry(u32),
    /// Rules of the bank, which keeps its reserve.
    Lending {
        /// Most loans per unit of the bank's own money. Debt above a lowered limit stays, and the
        /// bank lends nothing until it is repaid.
        leverage: u32,
        /// Charged on debt per tick, in basis points.
        interest: u32,
        /// Share of the market value of its capital that a firm can owe, in basis points.
        collateral: u32,
    },
    /// Destroy this share of every open firm's capital, in basis points, rounded down. Every firm
    /// keeps at least one unit, because a firm without capital is a closed one.
    Destruction(u32),
}

impl Simulation {
    /// Change the world from the coming tick on. Gives the flows of the change itself, which are
    /// audited like a tick's.
    ///
    /// # Errors
    ///
    /// Refuses a change to an institution the world does not have, a value outside the limits,
    /// and a policy that changes the period, the mint, or the vote. A refused change leaves the
    /// state unchanged.
    #[instrument(level = "debug", skip(self), fields(tick = self.tick))]
    pub fn intervene(&mut self, intervention: &Intervention) -> Result<Flows, Error> {
        let mut config = self.config.clone();
        let missing = |institution| Error::Intervention(institution);
        match intervention {
            Intervention::Policy(policy) => {
                Config::validate_government(policy)?;
                let government = config.government.as_mut().ok_or(missing("no government"))?;
                if !policy.is_bound_like(government) {
                    return Err(Error::Intervention(
                        "a policy cannot change the period, the mint, or the vote",
                    ));
                }
                *government = policy.clone();
            }
            &Intervention::Inheritance(inheritance) => config.inheritance = inheritance,
            &Intervention::Regrowth(regrowth) => config.regrowth = regrowth,
            &Intervention::Trade(trade) => config.trade = trade,
            &Intervention::Productivity(productivity) => {
                config.industry.as_mut().ok_or(missing("no industry"))?.productivity = productivity;
            }
            &Intervention::Automation(automation) => {
                config.industry.as_mut().ok_or(missing("no industry"))?.automation = automation;
            }
            &Intervention::Entry(entrants) => {
                config.industry.as_mut().ok_or(missing("no industry"))?.entrants = entrants;
            }
            &Intervention::Lending { leverage, interest, collateral } => {
                let credit = config.credit.as_mut().ok_or(missing("no bank"))?;
                (credit.leverage, credit.interest, credit.collateral) =
                    (leverage, interest, collateral);
            }
            &Intervention::Destruction(share) => {
                if config.industry.is_none() {
                    return Err(missing("no industry"));
                }
                if share > Government::WHOLE {
                    return Err(Error::Intervention("a share exceeds the whole"));
                }
            }
        }
        config.validate()?;
        self.config = config;
        let mut flows = Flows::default();
        if let &Intervention::Destruction(share) = intervention {
            for firm in self.firms.iter_mut().filter(|firm| firm.capital > 0) {
                let destroyed = Government::share(firm.capital, share).min(firm.capital - 1);
                firm.capital -= destroyed;
                flows.razed += destroyed;
            }
        }
        self.audit(&flows);
        Ok(flows)
    }
}
