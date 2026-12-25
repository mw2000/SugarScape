use sugarscape_engine::{Action, Agent, Config, Government, Simulation};

use crate::world::{World, log, real};

/// Which columns an observation has, and how many paths an agent chooses from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Farthest distance shown and offered. Agents with better sight do not benefit from it.
    pub reach: u32,
    /// The agent's own state.
    pub own: bool,
    /// The cells in sight.
    pub sight: bool,
    /// Prices and policy.
    pub public: bool,
}

impl Layout {
    const OWN: usize = 9;
    const CELL: usize = 3;
    const PUBLIC: usize = 8;

    /// Every block, as far as any agent of a world can see.
    #[must_use]
    pub fn full(config: &Config) -> Self {
        Self { reach: config.vision[1], own: true, sight: true, public: true }
    }

    /// Number of paths, including home.
    #[must_use]
    pub fn paths(self) -> usize {
        1 + 4 * self.reach as usize
    }

    /// Number of columns.
    #[must_use]
    pub fn width(self) -> usize {
        usize::from(self.own) * Self::OWN
            + usize::from(self.sight) * Self::CELL * self.paths()
            + usize::from(self.public) * Self::PUBLIC
    }

    /// Append one row of the observation and one of the mask.
    pub(crate) fn observe(
        self,
        world: &World,
        agent: &Agent,
        columns: &mut Vec<f32>,
        mask: &mut Vec<bool>,
    ) {
        let simulation = &world.simulation;
        let config = simulation.config();
        let age = simulation.tick() - agent.born;
        if self.own {
            columns.extend([
                log(agent.wealth[0]),
                log(agent.wealth[1]),
                real(agent.metabolism[0].into()),
                real(agent.metabolism[1].into()),
                real(agent.vision.into()),
                real(age.into()) / real(agent.lifespan.into()),
                real((agent.lifespan - age).into()) / 100.0,
                log(agent.cash),
                log(agent.income),
            ]);
        }
        let first_open = mask.len();
        mask.resize(first_open + self.paths(), false);
        let open = &mut mask[first_open..];
        let first_cell = columns.len();
        if self.sight {
            columns.resize(first_cell + Self::CELL * self.paths(), 0.0);
        }
        for (path, site, is_free) in simulation.view(agent) {
            let path = path as usize;
            if path >= self.paths() {
                continue;
            }
            open[path] = is_free;
            if self.sight {
                let on = |good: usize| {
                    let units = simulation.land()[good].get(site as usize).copied().unwrap_or(0);
                    real(units.into()) / real(config.capacity.into())
                };
                let state = if is_free { 1.0 } else { -1.0 };
                columns[first_cell + Self::CELL * path..][..Self::CELL].copy_from_slice(&[
                    on(0),
                    on(1),
                    state,
                ]);
            }
        }
        assert!(open[Action::HOME as usize], "home is always open");
        if self.public {
            columns.extend(Self::public(world, simulation, agent));
        }
    }

    fn public(world: &World, simulation: &Simulation, agent: &Agent) -> [f32; Self::PUBLIC] {
        let [sugar, spice] = world.prices.map(f32::ln_1p);
        let mut row = [sugar, spice, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        if let Some(government) = &simulation.config().government {
            let marginal = government
                .income_tax
                .iter()
                .rev()
                .find(|bracket| agent.income >= bracket[0].into())
                .map_or(0, |bracket| bracket[1]);
            let rates = [government.sales_tax, government.wealth_tax, government.estate_tax];
            for (column, rate) in row[2..6].iter_mut().zip(rates.into_iter().chain([marginal])) {
                *column = real(rate.into()) / real(Government::WHOLE.into());
            }
            row[6] = world.transfer.ln_1p();
            row[7] = real((simulation.tick() % government.period).into())
                / real(government.period.into());
        }
        row
    }
}
