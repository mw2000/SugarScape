use sugarscape_engine::{Flows, Simulation};
use sugarscape_metrics::Metrics;

/// The indicators that calibration compares with public statistics, restated by their textbook
/// definitions: rates as counts over the population at risk, shares from the Lorenz curve.
#[derive(Debug)]
pub struct Census;

impl Census {
    /// Check an observation of a world against the world and the flows of its tick.
    pub fn check(simulation: &Simulation, flows: &Flows, row: &Metrics) {
        let agents = simulation.agents();
        let living = Self::number(agents.len() as u64);
        let at_risk = (living + f64::from(flows.deaths) - f64::from(flows.births)).max(1.0);
        Self::near("birth_rate", row.birth_rate, f64::from(flows.births) / at_risk);
        Self::near("death_rate", row.death_rate, f64::from(flows.deaths) / at_risk);
        let tick = simulation.tick();
        let old = agents.iter().filter(|agent| agent.age(tick) > Metrics::ELDERLY_AGE - 1).count();
        Self::near("elderly_share", row.elderly_share, Self::number(old as u64) / living.max(1.0));

        let mut holdings: Vec<u64> =
            agents.iter().map(|agent| agent.wealth[0] + agent.wealth[1]).collect();
        holdings.sort_unstable();
        let total = Self::number(holdings.iter().sum());
        if total == 0.0 {
            let shares = [row.top_tenth_share, row.top_hundredth_share];
            assert_eq!(shares, [0.0; 2], "a share of nothing");
            return;
        }
        // The Lorenz curve joins the points (i / n, share of the poorest i) with straight lines.
        let lorenz = |above: usize, parts: usize| {
            let position = agents.len() * (parts - above);
            let (whole, rest) = (position / parts, position % parts);
            let below = Self::number(holdings[..whole].iter().sum());
            let next = Self::number(holdings.get(whole).copied().unwrap_or(0));
            let fraction = Self::number(rest as u64) / Self::number(parts as u64);
            (below + fraction * next) / total
        };
        Self::near("top_tenth_share", row.top_tenth_share, 1.0 - lorenz(1, 10));
        Self::near("top_hundredth_share", row.top_hundredth_share, 1.0 - lorenz(1, 100));
        Self::near("bottom_half_share", row.bottom_half_share, lorenz(1, 2));
        let shares = [row.top_hundredth_share, row.top_tenth_share, 1.0 - row.bottom_half_share];
        assert!(shares.is_sorted(), "a richer part holds more than a larger one: {shares:?}");
        assert!(row.top_hundredth_share >= 0.01 - 1e-12, "the richest hold less than their number");
    }

    fn near(name: &str, found: f64, expected: f64) {
        let error = (found - expected).abs();
        assert!(error <= 1e-9 * expected.abs().max(1.0), "{name}: {found}, not {expected}");
    }

    fn number(units: u64) -> f64 {
        f64::from(u32::try_from(units).expect("small worlds"))
    }
}
