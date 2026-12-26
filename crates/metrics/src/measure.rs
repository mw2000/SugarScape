use serde::{Deserialize, Serialize};
use sugarscape_engine::{Agent, Basket, Flows, Simulation};

/// End-of-tick stocks, within-tick flows and survivor wealth statistics.
///
/// Baskets hold sugar, then spice. Wealth is the unpriced sum of both.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Metrics {
    /// Simulation tick.
    pub tick: u32,
    /// Number of survivors.
    pub population: u32,
    /// What moved during the tick.
    pub flows: Flows,
    /// Goods remaining on the landscape.
    pub available: Basket,
    /// Money the government holds.
    pub treasury: u64,
    /// Flat rate or lowest bracket of the income tax in force, as a fraction.
    pub income_tax_rate: f64,
    /// Firms in business.
    pub firms: u32,
    /// Money firms hold.
    pub tills: u64,
    /// Goods firms hold.
    pub stocks: Basket,
    /// Goods firms hold as materials.
    pub materials: Basket,
    /// Capital of all firms.
    pub capital: u64,
    /// Capital per person.
    pub mean_capital: f64,
    /// Money firms owe.
    pub debt: u64,
    /// The bank's own money.
    pub vault: u64,
    /// The bank's uncovered losses.
    pub deficit: u64,
    /// Money people keep at the bank.
    pub deposits: u64,
    /// Workers as a fraction of the population at the start of the tick.
    pub employment_rate: f64,
    /// Money paid per worker. Zero when nobody worked.
    pub mean_wage: f64,
    /// Fraction of the starting population that died.
    pub death_rate: f64,
    /// Births as a fraction of the starting population.
    #[serde(default)]
    pub birth_rate: f64,
    /// Fraction of survivors at least `ELDERLY_AGE` ticks old.
    #[serde(default)]
    pub elderly_share: f64,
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
    /// Share of all holdings held by the richest tenth.
    #[serde(default)]
    pub top_tenth_share: f64,
    /// Share of all holdings held by the richest hundredth.
    #[serde(default)]
    pub top_hundredth_share: f64,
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
        let config = simulation.config();
        let brackets = config.government.as_ref().and_then(|g| g.income_tax.first());
        let mut row = Self {
            treasury: simulation.treasury(),
            vault: simulation.bank().vault,
            deficit: simulation.bank().deficit,
            income_tax_rate: brackets.map_or(0.0, |&[_, rate]| f64::from(rate) / 1e4),
            deposits: simulation.agents().iter().map(|agent| agent.deposit).sum(),
            ..Self::measure(simulation.tick(), simulation.agents(), available, flows)
        };
        let goods = 1 + usize::from(config.spice.is_some());
        for (number, firm) in simulation.firms().iter().enumerate() {
            row.firms += u32::from(firm.capital > 0);
            row.tills += firm.cash;
            row.stocks[number % goods] += firm.stock;
            row.materials[(number + 1) % goods] += firm.materials;
            row.capital += firm.capital;
            row.debt += firm.debt;
        }
        row.mean_capital = approximate(row.capital.into()) / f64::from(row.population.max(1));
        row
    }

    /// Measure one tick of a population. Accounts of the treasury, the firms, and the bank are left
    /// at zero.
    #[must_use]
    pub fn measure(tick: u32, agents: &[Agent], available: Basket, flows: &Flows) -> Self {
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

        let families: Vec<_> = agents
            .iter()
            .filter_map(|agent| Some((agent.origin?.wealth, holdings(agent))))
            .collect();
        let n = f64::from(population);
        let mean_wealth = approximate(total) / n.max(1.0);
        let mut theil = 0.0;
        for &value in values.iter().filter(|&&value| value > 0) {
            let ratio = approximate(value.into()) / mean_wealth;
            // The standard logarithm is the system's own, and its last digit varies between systems.
            theil += ratio * libm::log(ratio);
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
        let births = f64::from(flows.births);
        let before = (n + deaths - births).max(1.0);
        let elderly = agents.iter().filter(|agent| agent.age(tick) >= Self::ELDERLY_AGE).count();

        Self {
            tick,
            population,
            flows: *flows,
            available,
            treasury: 0,
            income_tax_rate: 0.0,
            firms: 0,
            tills: 0,
            stocks: [0; 2],
            materials: [0; 2],
            capital: 0,
            mean_capital: 0.0,
            debt: 0,
            vault: 0,
            deficit: 0,
            deposits: 0,
            employment_rate: f64::from(flows.employed) / before,
            mean_wage: approximate(flows.money.wages.into()) / f64::from(flows.employed.max(1)),
            death_rate: deaths / before,
            birth_rate: births / before,
            elderly_share: f64::from(u32::try_from(elderly).expect("subset of survivors"))
                / n.max(1.0),
            mean_wealth,
            median_wealth: approximate(twice_median) / 2.0,
            p10_wealth: decile(&values, 1),
            p90_wealth: decile(&values, 9),
            gini,
            theil: (theil / n.max(1.0)).max(0.0),
            bottom_half_share: approximate(twice_lower) / approximate((2 * total).max(1)),
            top_tenth_share: top_share(&values, total, 10),
            top_hundredth_share: top_share(&values, total, 100),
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
    /// Age in ticks from which `elderly_share` counts a survivor, the 65 years of public statistics
    /// when a tick is read as a year.
    pub const ELDERLY_AGE: u32 = 65;

    /// Geometric mean of an agent's goods, weighted by metabolism. With one good it is the holding.
    #[must_use]
    pub fn welfare_of(agent: &Agent) -> f64 {
        let [sugar, spice] = agent.wealth.map(|units| approximate(units.into()));
        let [a, b] = agent.metabolism.map(f64::from);
        if b > 0.0 {
            libm::exp((a * libm::log(sugar) + b * libm::log(spice)) / (a + b))
        } else {
            sugar
        }
    }

    /// Gini coefficient of values in increasing order. Zero for nobody and for nothing.
    #[must_use]
    pub fn gini_of(sorted: &[u64]) -> f64 {
        concentration(sorted).1
    }

    /// One count as a fraction of another. Zero of nothing is zero.
    #[must_use]
    pub fn ratio(part: u64, whole: u64) -> f64 {
        approximate(part.into()) / approximate(whole.max(1).into())
    }

    /// Units of all goods gathered from the land and made by firms: total production.
    #[must_use]
    pub fn harvest(&self) -> f64 {
        let units = self.flows.harvested.iter().chain(&self.flows.produced);
        approximate(units.map(|&units| u128::from(units)).sum())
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

/// Share of the total held by the richest `1 / parts` of sorted values, taking the same fraction of
/// the holding of the person on the boundary. Zero for nobody and for nothing.
fn top_share(sorted: &[u64], total: u128, parts: usize) -> f64 {
    let (whole, part) = (sorted.len() / parts, sorted.len() % parts);
    let richest = &sorted[sorted.len() - whole..];
    let boundary = sorted.len().checked_sub(whole + 1).map_or(0, |index| sorted[index]);
    let held: u128 = richest.iter().copied().map(u128::from).sum();
    // Units scaled by `parts`: < 2^64 units * 2^32 agents * 2^7 parts fits u128.
    let scaled = held * parts as u128 + part as u128 * u128::from(boundary);
    approximate(scaled) / approximate((total * parts as u128).max(1))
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
