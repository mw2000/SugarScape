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
    /// Capacity of each good at its peaks.
    pub capacity: u32,
    /// Units of each good regrown per cell and tick, up to the cell's capacity.
    pub regrowth: u32,
    /// Inclusive range the age at death is drawn from.
    pub lifespan: [u32; 2],
    /// Initial units of each good per founder, and the price of a child to its parents.
    pub wealth: u32,
    /// Inclusive range vision is drawn from.
    pub vision: [u32; 2],
    /// Inclusive range sugar metabolism is drawn from.
    pub metabolism: [u32; 2],
    /// Inclusive range spice metabolism is drawn from. Without it the world has no spice.
    pub spice: Option<[u32; 2]>,
    /// Most deals a pair of neighbors makes per tick. Zero forbids trade.
    pub trade: u32,
    /// Inclusive range of ages at which agents have children. Without it nobody is born.
    pub fertility: Option<[u32; 2]>,
    /// Whether living children receive an estate. Otherwise it is destroyed.
    pub inheritance: bool,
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
            lifespan: [1_000, 1_000],
            wealth: 15,
            vision: [1, 6],
            metabolism: [1, 4],
            spice: None,
            trade: 0,
            fertility: None,
            inheritance: false,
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
    /// Most ticks a world can run.
    pub const TICKS_MAX: u32 = 1 << 20;
    /// Most deals per pair and tick.
    pub const TRADE_MAX: u32 = 1 << 10;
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
        let ranges = [
            (Some(self.lifespan), Self::LIFESPAN_MAX, "lifespan out of range"),
            (Some(self.vision), Self::VISION_MAX, "vision out of range"),
            (Some(self.metabolism), Self::CAPACITY_MAX, "metabolism out of range"),
            (self.spice, Self::CAPACITY_MAX, "spice out of range"),
            (self.fertility, Self::LIFESPAN_MAX, "fertility out of range"),
        ]
        .map(|(range, max, broken)| {
            (range.is_none_or(|[low, high]| 1 <= low && low <= high && high <= max), broken)
        });
        let checks = [
            (cells >= 1, "the world has no cells"),
            (cells <= Self::CELLS_MAX.into(), "the world has too many cells"),
            (self.agents >= 1, "agents must be positive"),
            (u64::from(self.agents) <= cells, "more agents than cells"),
            (within(self.capacity, Self::CAPACITY_MAX), "capacity out of range"),
            (within(self.regrowth, self.capacity), "regrowth must be in 1..=capacity"),
            (within(self.wealth, Self::WEALTH_MAX), "wealth out of range"),
            (self.trade <= Self::TRADE_MAX, "trade out of range"),
            (self.trade == 0 || self.spice.is_some(), "trade needs spice"),
            (!self.inheritance || self.fertility.is_some(), "inheritance needs fertility"),
        ];
        match ranges.iter().chain(&checks).find(|(holds, _)| !holds) {
            Some((_, broken)) => Err(Error::Config(broken)),
            None => Ok(()),
        }
    }

    /// Number of cells. Call only on a validated configuration.
    pub(crate) fn cells(&self) -> u32 {
        self.width.checked_mul(self.height).expect("validated world size")
    }

    /// Number of goods in this world.
    pub(crate) fn goods(&self) -> usize {
        1 + usize::from(self.spice.is_some())
    }

    /// Adjacent cells, never the cell itself. A narrow torus can repeat one.
    pub(crate) fn neighbors(&self, cell: u32) -> impl Iterator<Item = u32> + use<> {
        let (width, height) = (self.width, self.height);
        let axes = [(cell % width, width, 1), (cell / width, height, width)];
        let wraps = self.torus;
        axes.into_iter().flat_map(move |(at, length, stride)| {
            let around = wraps && length > 1;
            let last = (length - 1) * stride;
            let before = if at > 0 { Some(cell - stride) } else { around.then(|| cell + last) };
            let ahead = at + 1 < length;
            let after = if ahead { Some(cell + stride) } else { around.then(|| cell - last) };
            before.into_iter().chain(after)
        })
    }
}

fn within(value: u32, max: u32) -> bool {
    (1..=max).contains(&value)
}

// All of one good ever to exist fits u64: endowments, full land, and regrowth in every tick.
const _: () = {
    let land = Config::CAPACITY_MAX as u128 * (Config::TICKS_MAX as u128 + 1);
    let stock = Config::CELLS_MAX as u128 * (land + Config::WEALTH_MAX as u128);
    // Barter multiplies two prices, and pricing a harvest multiplies a stock by two settings.
    assert!(stock < 1 << 63);
};
