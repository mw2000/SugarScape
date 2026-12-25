use sugarscape_engine::Government;
use sugarscape_metrics::Metrics;

use crate::world::{World, real};

/// A world as a planner sees it, and as different ideas of a good society score it.
#[derive(Clone, Copy, Debug)]
pub struct Social;

impl Social {
    /// Names of the indicators, in order.
    pub const INDICATORS: [&str; 14] = [
        "population",
        "log_mean_wealth",
        "gini",
        "poverty_rate",
        "log_welfare",
        "harvest",
        "log_mean_cash",
        "cash_gini",
        "log_sugar_price",
        "log_spice_price",
        "treasury_share",
        "sales_tax",
        "wealth_tax",
        "estate_tax",
    ];

    /// Names of the objectives, in order. More is better for each.
    pub const OBJECTIVES: [&str; 7] = [
        "utilitarian",
        "logarithmic",
        "maximin",
        "equality_adjusted",
        "productivity",
        "poverty",
        "survival",
    ];

    /// Population and harvest are per founder, and the harvest per tick.
    pub(crate) fn indicators(world: &World) -> [f64; Self::INDICATORS.len()] {
        let row = world.observe();
        let config = world.simulation.config();
        let cash = row.mean_cash * f64::from(row.population);
        let treasury = f64::from(real(row.treasury));
        let rates = config.government.as_ref().map_or([0; 3], |government| {
            [government.sales_tax, government.wealth_tax, government.estate_tax]
        });
        let [sales_tax, wealth_tax, estate_tax] =
            rates.map(|rate| f64::from(rate) / f64::from(Government::WHOLE));
        [
            f64::from(row.population) / f64::from(config.agents),
            row.mean_wealth.ln_1p(),
            row.gini,
            row.poverty_rate,
            row.welfare.ln_1p(),
            Self::productivity(world),
            row.mean_cash.ln_1p(),
            row.cash_gini,
            f64::from(world.prices[0].ln_1p()),
            f64::from(world.prices[1].ln_1p()),
            treasury / (treasury + cash).max(1.0),
            sales_tax,
            wealth_tax,
            estate_tax,
        ]
    }

    /// Sums over people are divided by the number of founders, so that a death is never a gain.
    pub(crate) fn objectives(world: &World) -> [f64; Self::OBJECTIVES.len()] {
        let row = world.observe();
        let agents = world.simulation.agents();
        let founders = f64::from(world.simulation.config().agents);
        let survival = f64::from(row.population) / founders;
        let utilitarian = row.welfare * survival;
        let logarithms: f64 = agents.iter().map(|agent| Metrics::welfare_of(agent).ln_1p()).sum();
        let least = agents.iter().map(Metrics::welfare_of).min_by(f64::total_cmp);
        [
            utilitarian,
            logarithms / founders,
            least.unwrap_or(0.0),
            utilitarian * (1.0 - row.gini),
            Self::productivity(world),
            if agents.is_empty() { -1.0 } else { -row.poverty_rate },
            survival,
        ]
    }

    fn productivity(world: &World) -> f64 {
        let founders = f64::from(world.simulation.config().agents);
        f64::from(world.output()) / founders
    }
}
