use serde::{Deserialize, Serialize};
use sugarscape_engine::{Agent, Basket, Flows, Money, Simulation};

/// End-of-tick stocks, within-tick flows and survivor wealth statistics.
///
/// Baskets hold sugar, then spice. Wealth is the unpriced sum of both.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Metrics {
    /// Simulation tick.
    pub tick: u32,
    /// Number of survivors.
    pub population: u32,
    /// Goods remaining on the landscape.
    pub available: Basket,
    /// Goods transferred from landscape to agents.
    pub harvested: Basket,
    /// Goods metabolized by agents.
    pub consumed: Basket,
    /// Goods lost with departing agents.
    pub expired: Basket,
    /// Goods added to the landscape.
    pub regenerated: Basket,
    /// Goods removed from the landscape by the shock.
    pub destroyed: Basket,
    /// Goods passed from the dead to their children.
    pub inherited: Basket,
    /// Goods exchanged between neighbors.
    pub traded: Basket,
    /// Goods given to newborns by their parents.
    pub endowed: Basket,
    /// Goods sold at auction.
    pub sold: Basket,
    /// Money paid to the sellers of each good.
    pub revenue: Basket,
    /// Money the government holds.
    pub treasury: u64,
    /// Buyers to the treasury.
    pub sales_tax: u64,
    /// Sellers to the treasury.
    pub income_tax: u64,
    /// Holders of cash to the treasury.
    pub wealth_tax: u64,
    /// Heirs to the treasury.
    pub estate_tax: u64,
    /// Money of the heirless to the treasury.
    pub escheated: u64,
    /// The treasury to agents.
    pub transferred: u64,
    /// Money created for the treasury.
    pub issued: u64,
    /// Income tax forgiven for lack of cash.
    pub uncollected: u64,
    /// Transfers promised but not funded.
    pub shortfall: u64,
    /// Number of barter exchanges.
    pub deals: u64,
    /// Number of agents born this tick.
    pub births: u32,
    /// Number of agents that died this tick.
    pub deaths: u32,
    /// Fraction of the starting population that died.
    pub death_rate: f64,
    /// Arithmetic mean of survivor sugar holdings.
    pub mean_wealth: f64,
    /// Middle holding, averaging the middle pair for an even population.
    pub median_wealth: f64,
    /// Interpolated tenth percentile of holdings.
    pub p10_wealth: f64,
    /// Interpolated ninetieth percentile of holdings.
    pub p90_wealth: f64,
    /// Population Gini coefficient of holdings.
    pub gini: f64,
    /// Theil T index of holdings in natural logarithm units.
    pub theil: f64,
    /// Lorenz curve ordinate at half the population.
    pub bottom_half_share: f64,
    /// Fraction of survivors with less than half the median holding.
    pub poverty_rate: f64,
    /// Mean Cobb-Douglas welfare, in units of a balanced basket.
    pub welfare: f64,
    /// Arithmetic mean of survivors' money.
    pub mean_cash: f64,
    /// Population Gini coefficient of money.
    pub cash_gini: f64,
    /// Mean money paid per unit of sugar sold. Zero when none was.
    pub sugar_price: f64,
    /// Mean money paid per unit of spice sold. Zero when none was.
    pub spice_price: f64,
    /// Survivors who were born to parents rather than founded.
    pub descendants: u32,
    /// Rank correlation of descendants' wealth with their parents' wealth at their birth.
    pub persistence: f64,
}

impl Metrics {
    /// Measure a world and the flows of the tick that led to it.
    #[must_use]
    pub fn observe(simulation: &Simulation, flows: &Flows) -> Self {
        let sum = |land: &Vec<u32>| land.iter().map(|&units| u64::from(units)).sum();
        let available = simulation.land().each_ref().map(sum);
        Self::measure(
            simulation.tick(),
            simulation.agents(),
            available,
            simulation.treasury(),
            flows,
        )
    }

    /// Measure one tick without modifying the simulation or writing to disk.
    #[must_use]
    pub fn measure(
        tick: u32,
        agents: &[Agent],
        available: Basket,
        treasury: u64,
        flows: &Flows,
    ) -> Self {
        let mut values: Vec<u64> = agents.iter().map(holdings).collect();
        let population = u32::try_from(values.len()).expect("survivor count fits u32");
        values.sort_unstable();

        let (total, gini) = concentration(&values);
        let mut purses: Vec<u64> = agents.iter().map(|agent| agent.cash).collect();
        purses.sort_unstable();
        let (cash, cash_gini) = concentration(&purses);
        let price = |good: usize| {
            approximate(flows.revenue[good].into()) / approximate(flows.sold[good].max(1).into())
        };
        let Money {
            sales_tax,
            income_tax,
            wealth_tax,
            estate_tax,
            escheated,
            transferred,
            issued,
            uncollected,
            shortfall,
            ..
        } = flows.money;

        let families: Vec<_> = agents
            .iter()
            .filter_map(|agent| Some((agent.origin?.wealth, holdings(agent))))
            .collect();
        let n = f64::from(population);
        let mean_wealth = approximate(total) / n.max(1.0);
        let mut theil = 0.0;
        for &value in values.iter().filter(|&&value| value > 0) {
            let ratio = approximate(value.into()) / mean_wealth;
            theil += ratio * ratio.ln();
        }

        let half = values.len() / 2;
        let lower_total: u128 = values[..half].iter().copied().map(u128::from).sum();
        let middle = if values.is_empty() { 0 } else { u128::from(values[half]) };
        let twice_median = if population.is_multiple_of(2) && half > 0 {
            u128::from(values[half - 1]) + middle
        } else {
            2 * middle
        };
        let twice_lower = 2 * lower_total + u128::from(population % 2) * middle;
        let poor = values.partition_point(|&x| 4 * u128::from(x) < twice_median);
        let deaths = f64::from(flows.deaths);

        Self {
            tick,
            population,
            available,
            harvested: flows.harvested,
            consumed: flows.consumed,
            expired: flows.expired,
            regenerated: flows.regenerated,
            destroyed: flows.destroyed,
            inherited: flows.inherited,
            traded: flows.traded,
            endowed: flows.endowed,
            sold: flows.sold,
            revenue: flows.revenue,
            treasury,
            sales_tax,
            income_tax,
            wealth_tax,
            estate_tax,
            escheated,
            transferred,
            issued,
            uncollected,
            shortfall,
            deals: flows.deals,
            births: flows.births,
            deaths: flows.deaths,
            death_rate: deaths / (n + deaths - f64::from(flows.births)).max(1.0),
            mean_wealth,
            median_wealth: approximate(twice_median) / 2.0,
            p10_wealth: decile(&values, 1),
            p90_wealth: decile(&values, 9),
            gini,
            theil: (theil / n.max(1.0)).max(0.0),
            bottom_half_share: approximate(twice_lower) / approximate((2 * total).max(1)),
            poverty_rate: f64::from(u32::try_from(poor).expect("subset of survivors")) / n.max(1.0),
            welfare: agents.iter().map(Self::welfare_of).sum::<f64>() / n.max(1.0),
            mean_cash: approximate(cash) / n.max(1.0),
            cash_gini,
            sugar_price: price(0),
            spice_price: price(1),
            descendants: u32::try_from(families.len()).expect("subset of survivors"),
            persistence: rank_correlation(&families),
        }
    }
}

impl Metrics {
    /// Geometric mean of an agent's goods, weighted by metabolism. With one good it is the holding.
    #[must_use]
    pub fn welfare_of(agent: &Agent) -> f64 {
        let [sugar, spice] = agent.wealth.map(|units| approximate(units.into()));
        let [a, b] = agent.metabolism.map(f64::from);
        if b > 0.0 { ((a * sugar.ln() + b * spice.ln()) / (a + b)).exp() } else { sugar }
    }

    /// Units of all goods gathered: total production.
    #[must_use]
    pub fn harvest(&self) -> f64 {
        approximate(self.harvested.iter().map(|&units| u128::from(units)).sum())
    }
}

/// Sum and Gini coefficient of sorted values.
fn concentration(sorted: &[u64]) -> (u128, f64) {
    // Each new value contributes its difference with every earlier one.
    // With < 2^32 agents and < 2^64 units each, even n * total fits u128.
    let mut total = 0_u128;
    let mut differences = 0_u128;
    for (i, &value) in sorted.iter().enumerate() {
        differences += i as u128 * u128::from(value) - total;
        total += u128::from(value);
    }
    let scale = (sorted.len() as u128 * total).max(1);
    (total, approximate(differences) / approximate(scale))
}

fn holdings(agent: &Agent) -> u64 {
    agent.wealth.iter().sum()
}

/// Spearman's coefficient with tied values sharing their mean rank. Zero if either side is constant.
fn rank_correlation(pairs: &[(u64, u64)]) -> f64 {
    let left = centered_ranks(pairs.iter().map(|pair| pair.0));
    let right = centered_ranks(pairs.iter().map(|pair| pair.1));
    let product = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let scale = (product(&left, &left) * product(&right, &right)).sqrt();
    if scale > 0.0 { product(&left, &right) / scale } else { 0.0 }
}

/// Twice each value's rank, measured from the middle: values below it minus values above it.
fn centered_ranks(values: impl Iterator<Item = u64> + Clone) -> Vec<f64> {
    let mut sorted: Vec<_> = values.clone().collect();
    sorted.sort_unstable();
    let count = |count: usize| f64::from(u32::try_from(count).expect("subset of survivors"));
    values
        .map(|value| {
            let below = sorted.partition_point(|&other| other < value);
            let above = sorted.len() - sorted.partition_point(|&other| other <= value);
            count(below) - count(above)
        })
        .collect()
}

fn decile(values: &[u64], tenth: u64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let rank = tenth * (values.len() as u64 - 1);
    let i = usize::try_from(rank / 10).expect("rank within slice");
    let remainder = u128::from(rank % 10);
    let lower = u128::from(values[i]);
    let upper = u128::from(values[i + usize::from(remainder != 0)]);
    approximate(10 * lower + remainder * (upper - lower)) / 10.0
}

/// Nearest-magnitude float, assembled from exactly representable 32-bit limbs.
fn approximate(value: u128) -> f64 {
    (0..4).rev().fold(0.0, |sum, limb| {
        let bits = u32::try_from((value >> (32 * limb)) & 0xffff_ffff).expect("masked to 32 bits");
        sum * 4_294_967_296.0 + f64::from(bits)
    })
}
