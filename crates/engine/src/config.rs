use serde::{Deserialize, Serialize};

use crate::{Credit, Error, Government, Industry, Market};

/// How cell capacities are arranged.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Landscape {
    /// Two resource peaks with concentric terraces.
    Peaks,
    /// The same capacities as `Peaks`, shuffled across cells: equal scarcity, no clusters.
    Scattered,
}

/// Who wins among cells that are equally good and equally near.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Ties {
    /// A draw, for each agent and tick anew.
    Random,
    /// The lowest index. This pushes everyone toward the first cells of the map.
    Index,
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
    /// Whether founders start at every age they can have, each equally likely. Otherwise all are
    /// newborn, and die at about the same time.
    pub mixed_ages: bool,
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
    /// Money each founder starts with. Zero means there is none.
    pub cash: u32,
    /// Where goods are sold for money. Needs cash.
    pub market: Option<Market>,
    /// Taxes and transfers. Needs cash.
    pub government: Option<Government>,
    /// Firms that hire people. Needs a market.
    pub industry: Option<Industry>,
    /// A bank that lends to firms. Needs an industry.
    pub credit: Option<Credit>,
    /// Whether sight and movement wrap around the edges.
    pub torus: bool,
    /// Arrangement of capacities.
    pub landscape: Landscape,
    /// How agents choose among equally good cells.
    pub ties: Ties,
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
            mixed_ages: false,
            wealth: 15,
            vision: [1, 6],
            metabolism: [1, 4],
            spice: None,
            trade: 0,
            fertility: None,
            inheritance: false,
            cash: 0,
            market: None,
            government: None,
            industry: None,
            credit: None,
            torus: true,
            landscape: Landscape::Peaks,
            ties: Ties::Random,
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
    /// Most money per founder, and per transfer.
    pub const CASH_MAX: u32 = 1 << 24;
    /// Most money of all founders together.
    pub const MONEY_MAX: u64 = 1 << 44;
    /// Most money created per period.
    pub const MINT_MAX: u32 = 1 << 24;
    /// Most auctions per good and tick.
    pub const ROUNDS_MAX: u32 = 1 << 7;
    /// Longest time between assessments.
    pub const PERIOD_MAX: u32 = 1 << 10;
    /// Most firms.
    pub const FIRMS_MAX: u32 = 1 << 12;
    /// Most capital per firm.
    pub const CAPITAL_MAX: u32 = 1 << 24;
    /// Highest productivity, in basis points.
    pub const PRODUCTIVITY_MAX: u32 = 1 << 20;
    /// Most money a bank starts with.
    pub const RESERVE_MAX: u32 = 1 << 30;
    /// Most loans per unit of a bank's own money.
    pub const LEVERAGE_MAX: u32 = 1 << 5;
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
            (self.cash <= Self::CASH_MAX, "cash out of range"),
            (
                u64::from(self.agents) * u64::from(self.cash) <= Self::MONEY_MAX,
                "founders have too much cash together",
            ),
            (self.cash > 0 || self.market.is_none(), "a market needs cash"),
            (self.cash > 0 || self.government.is_none(), "a government needs cash"),
            (
                self.market.is_none_or(|market| within(market.rounds, Self::ROUNDS_MAX)),
                "rounds out of range",
            ),
            (
                self.market.is_none_or(|market| within(market.thrift, Self::CAPACITY_MAX)),
                "thrift out of range",
            ),
            (self.trade == 0 || self.spice.is_some(), "trade needs spice"),
            (!self.inheritance || self.fertility.is_some(), "inheritance needs fertility"),
        ];
        match ranges.iter().chain(&checks).find(|(holds, _)| !holds) {
            Some((_, broken)) => Err(Error::Config(broken)),
            None => self.government.as_ref().map_or(Ok(()), Self::validate_government),
        }?;
        self.validate_industry()
    }

    fn validate_industry(&self) -> Result<(), Error> {
        let Some(industry) = self.industry else {
            return match self.credit {
                Some(_) => Err(Error::Config("credit needs an industry")),
                None => Ok(()),
            };
        };
        let credit = self.credit.unwrap_or_default();
        let whole = Government::WHOLE;
        let checks = [
            (self.market.is_some(), "an industry needs a market"),
            (within(industry.firms, Self::FIRMS_MAX), "firms out of range"),
            (industry.firms <= self.agents, "more firms than founders"),
            (industry.cash <= Self::CASH_MAX, "cash of firms out of range"),
            (within(industry.capital, Self::CAPITAL_MAX), "capital out of range"),
            (within(industry.productivity, Self::PRODUCTIVITY_MAX), "productivity out of range"),
            (industry.depreciation < whole, "depreciation out of range"),
            (industry.automation <= whole, "automation out of range"),
            (industry.arrival <= Self::TICKS_MAX, "arrival out of range"),
            (industry.adjustment <= whole, "adjustment out of range"),
            (industry.patience <= Self::TICKS_MAX, "patience out of range"),
            (industry.materials < whole, "materials out of range"),
            (industry.materials == 0 || self.spice.is_some(), "materials need a second good"),
            (within(industry.entrants, Self::FIRMS_MAX), "entrants out of range"),
            (within(credit.reserve, Self::RESERVE_MAX), "reserve out of range"),
            (within(credit.leverage, Self::LEVERAGE_MAX), "leverage out of range"),
            (credit.interest <= whole, "interest out of range"),
            (credit.collateral <= whole, "collateral out of range"),
            (credit.saving <= whole, "saving out of range"),
            (credit.deposit_rate <= whole, "deposit rate out of range"),
        ];
        match checks.iter().find(|(holds, _)| !holds) {
            Some((_, broken)) => Err(Error::Config(broken)),
            None => Ok(()),
        }
    }

    pub(crate) fn validate_government(government: &Government) -> Result<(), Error> {
        let Government { sales_tax, wealth_tax, estate_tax, .. } = *government;
        let brackets = &government.income_tax;
        let rates = brackets.iter().map(|bracket| bracket[1]);
        let checks = [
            (within(government.period, Self::PERIOD_MAX), "period out of range"),
            (
                [sales_tax, wealth_tax, estate_tax]
                    .into_iter()
                    .chain(rates)
                    .all(|rate| rate <= Government::WHOLE),
                "a tax rate exceeds the whole",
            ),
            (brackets.len() <= Government::BRACKETS_MAX, "too many income tax brackets"),
            (brackets.is_sorted_by(|a, b| a[0] < b[0]), "income tax brackets must increase"),
            (government.transfer <= Self::CASH_MAX, "transfer out of range"),
            (government.below != Some(0), "nobody has less than no cash"),
            (government.mint <= Self::MINT_MAX, "mint out of range"),
            (
                government.vote.is_none_or(|vote| within(vote.step, Government::WHOLE)),
                "a voting step out of range",
            ),
            (
                government.vote.is_none() || matches!(brackets[..], [] | [[0, _]]),
                "people vote on a flat income tax",
            ),
        ];
        match checks.iter().find(|(holds, _)| !holds) {
            Some((_, broken)) => Err(Error::Config(broken)),
            None => Ok(()),
        }
    }

    /// Money of founders, firms, and the bank, and all that the government can have created after
    /// some ticks. Call only on a validated configuration.
    pub(crate) fn money(&self, tick: u32) -> u64 {
        let issued = self.government.as_ref().map_or(0, |government| {
            u64::from(government.mint) * u64::from(tick / government.period)
        });
        let firms = self
            .industry
            .map_or(0, |industry| u64::from(industry.firms) * u64::from(industry.cash));
        let reserve = self.credit.map_or(0, |credit| credit.reserve.into());
        u64::from(self.agents) * u64::from(self.cash) + firms + reserve + issued
    }

    /// Number of cells. Call only on a validated configuration.
    pub(crate) fn cells(&self) -> u32 {
        self.width.checked_mul(self.height).expect("validated world size")
    }

    /// Number of goods in this world.
    pub(crate) fn goods(&self) -> usize {
        1 + usize::from(self.spice.is_some())
    }

    /// Every cell an agent sees from its home, ray by ray: west, east, north, and south. Gives the
    /// direction, the distance, and the cell. A torus shows no cell twice in one direction.
    pub(crate) fn sight(
        &self,
        home: u32,
        vision: u32,
    ) -> impl Iterator<Item = (u32, u32, u32)> + use<> {
        let (width, height, torus) = (self.width, self.height, self.torus);
        let (x, y) = (home % width, home / width);
        // Cells before the edge, cells in the ring, index stride, and whether indexes grow.
        let rays = [
            (x, width, 1, false),
            (width - 1 - x, width, 1, true),
            (y, height, width, false),
            (height - 1 - y, height, width, true),
        ];
        (0..).zip(rays).flat_map(move |(direction, (edge, ring, stride, forward))| {
            let reach = if torus { ring - 1 } else { edge };
            (1..=vision.min(reach)).map(move |distance| {
                let (cells, ahead) = if distance <= edge {
                    (distance, forward)
                } else {
                    (ring - distance, !forward)
                };
                let site = if ahead { home + cells * stride } else { home - cells * stride };
                (direction, distance, site)
            })
        })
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
    // `Industry::output_max` with every setting at its limit, rounded up: 105 * 2^13.2 * 2^6.
    let output = Config::FIRMS_MAX as u128 * Config::TICKS_MAX as u128 * (1 << 26);
    // Barter multiplies two prices, and pricing a harvest multiplies a stock by two settings.
    assert!(stock + output < 1 << 63);
};

// Income over a period fits u64: at most all money for one unit of each good in every auction,
// and once a tick as wages, as dividends, from the bank, and as interest on deposits.
const _: () = {
    let firms = Config::FIRMS_MAX as u128 * Config::CASH_MAX as u128;
    let bank = Config::RESERVE_MAX as u128 * (1 + Config::LEVERAGE_MAX as u128);
    let minted = Config::MINT_MAX as u128 * Config::TICKS_MAX as u128;
    let money = Config::MONEY_MAX as u128 + firms + bank + minted;
    let streams = (2 * Config::ROUNDS_MAX as u128 + 4) * Config::PERIOD_MAX as u128;
    assert!(money * streams < 1 << 64);
};
