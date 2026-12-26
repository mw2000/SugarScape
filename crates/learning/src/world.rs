use sugarscape_engine::{Action, Alone, Config, Error, Flows, Simulation};
use sugarscape_metrics::Metrics;

/// One simulation and what its inhabitants and government remember of it.
#[derive(Clone, Debug)]
pub(crate) struct World {
    pub(crate) simulation: Simulation,
    /// Money paid per unit of each good in the last tick. Zero when none was sold.
    pub(crate) prices: [f32; 2],
    /// Money paid out per living person at the last assessment.
    pub(crate) transfer: f32,
    harvest: u64,
    /// Tick from which the harvest is counted.
    since: u32,
    last: Flows,
}

impl World {
    pub(crate) fn new(config: Config) -> Result<Self, Error> {
        Simulation::new(config).map(Self::from)
    }

    pub(crate) fn act(&mut self, actions: &[Action]) -> Result<(), Error> {
        let flows = self.simulation.act(0, actions, &Alone)?;
        self.prices = [0, 1].map(|good| real(flows.revenue[good]) / real(flows.sold[good].max(1)));
        self.harvest += flows.harvested.iter().chain(&flows.produced).sum::<u64>();
        let government = self.simulation.config().government.as_ref();
        if government.is_some_and(|g| self.simulation.tick().is_multiple_of(g.period)) {
            let population = self.simulation.agents().len().max(1) as u64;
            self.transfer = real(flows.money.transferred) / real(population);
        }
        self.last = flows;
        Ok(())
    }

    /// Follow the built-in rule for some ticks, and count the harvest from here on.
    pub(crate) fn advance(&mut self, ticks: u32) -> Result<(), Error> {
        (self.harvest, self.since) = (0, self.simulation.tick());
        (0..ticks).try_for_each(|_| self.act(&[]))
    }

    /// Goods harvested and made per tick since the last advance began, or since the world was founded.
    pub(crate) fn output(&self) -> f32 {
        real(self.harvest) / real((self.simulation.tick() - self.since).max(1).into())
    }

    /// Statistics of the current state.
    pub(crate) fn observe(&self) -> Metrics {
        Metrics::observe(&self.simulation, &self.last)
    }
}

impl From<Simulation> for World {
    fn from(simulation: Simulation) -> Self {
        let since = simulation.tick();
        Self {
            simulation,
            prices: [0.0; 2],
            transfer: 0.0,
            harvest: 0,
            since,
            last: Flows::default(),
        }
    }
}

/// Nearest representable number, up to rounding in the last place.
pub(crate) fn real(value: u64) -> f32 {
    (0..4).rev().fold(0.0, |sum, limb| {
        let bits = u16::try_from(value >> (16 * limb) & 0xffff).expect("masked to 16 bits");
        sum * 65_536.0 + f32::from(bits)
    })
}

pub(crate) fn log(value: u64) -> f32 {
    real(value).ln_1p()
}
