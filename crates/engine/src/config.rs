use serde::{Deserialize, Serialize};

use crate::Error;

/// How cell capacities are arranged.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Landscape {
    /// Two resource peaks with concentric terraces.
    Peaks,
    /// The same capacities as `Peaks`, shuffled across cells: equal scarcity, no clusters.
    Scattered,
}

/// Everything that determines a history, apart from the shocks.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Cells per row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Initial population, at most one per cell.
    pub agents: u32,
    /// Sugar capacity at a peak.
    pub capacity: u32,
    /// Sugar regrown per cell and tick, up to the cell's capacity.
    pub regrowth: u32,
    /// Tick at which every agent still alive dies.
    pub lifespan: u32,
    /// Initial sugar per agent.
    pub wealth: u32,
    /// Inclusive range vision is drawn from.
    pub vision: [u32; 2],
    /// Inclusive range metabolism is drawn from.
    pub metabolism: [u32; 2],
    /// Whether sight and movement wrap around the edges.
    pub torus: bool,
    /// Arrangement of capacities.
    pub landscape: Landscape,
    /// Key of every random draw.
    pub seed: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            width: 50,
            height: 50,
            agents: 400,
            capacity: 4,
            regrowth: 1,
            lifespan: 1_000,
            wealth: 15,
            vision: [1, 6],
            metabolism: [1, 4],
            torus: true,
            landscape: Landscape::Peaks,
            seed: 0,
        }
    }
}

impl Config {
    /// Most cells in a world.
    pub const CELLS_MAX: u32 = 1 << 26;
    /// Largest peak capacity.
    pub const CAPACITY_MAX: u32 = 1 << 16;
    /// Longest lifespan.
    pub const LIFESPAN_MAX: u32 = 1 << 20;
    /// Largest initial endowment.
    pub const WEALTH_MAX: u32 = 1 << 20;
    /// Farthest sight.
    pub const VISION_MAX: u32 = 1 << 10;

    /// Check the limits.
    ///
    /// # Errors
    ///
    /// Names the first limit the configuration breaks.
    pub fn validate(&self) -> Result<(), Error> {
        let cells = u64::from(self.width) * u64::from(self.height);
        let checks = [
            (cells >= 1, "the world has no cells"),
            (cells <= Self::CELLS_MAX.into(), "the world has too many cells"),
            (self.agents >= 1, "agents must be positive"),
            (u64::from(self.agents) <= cells, "more agents than cells"),
            (within(self.capacity, Self::CAPACITY_MAX), "capacity out of range"),
            (within(self.regrowth, self.capacity), "regrowth must be in 1..=capacity"),
            (within(self.lifespan, Self::LIFESPAN_MAX), "lifespan out of range"),
            (within(self.wealth, Self::WEALTH_MAX), "wealth out of range"),
            (self.vision[0] <= self.vision[1], "vision range is reversed"),
            (within(self.vision[0], Self::VISION_MAX), "vision out of range"),
            (within(self.vision[1], Self::VISION_MAX), "vision out of range"),
            (self.metabolism[0] <= self.metabolism[1], "metabolism range is reversed"),
            (within(self.metabolism[0], Self::CAPACITY_MAX), "metabolism out of range"),
            (within(self.metabolism[1], Self::CAPACITY_MAX), "metabolism out of range"),
        ];
        match checks.iter().find(|(holds, _)| !holds) {
            Some((_, broken)) => Err(Error::Config(broken)),
            None => Ok(()),
        }
    }

    /// Number of cells. Call only on a validated configuration.
    pub(crate) fn cells(&self) -> u32 {
        self.width.checked_mul(self.height).expect("validated world size")
    }
}

fn within(value: u32, max: u32) -> bool {
    (1..=max).contains(&value)
}

// The largest possible stock fits u64: one harvest per agent and tick, plus endowments and land.
const _: () = {
    let cells = Config::CELLS_MAX as u128;
    let harvest = Config::CAPACITY_MAX as u128 * Config::LIFESPAN_MAX as u128;
    let stock = cells * (harvest + Config::WEALTH_MAX as u128 + Config::CAPACITY_MAX as u128);
    assert!(stock <= u64::MAX as u128);
};
