use std::cmp::Reverse;

use tracing::{Span, field, info, instrument};

use crate::draws::{Draws, Purpose, Stream};
use crate::family::Estate;
use crate::market::{Book, Order};
use crate::terrain::Terrain;
use crate::workers::split;
use crate::{Action, Agent, Alone, Bank, Basket, Config, Error, Firm, Flows, Ties, Workers};

/// Nobody stands on the cell and nobody has claimed it.
pub(crate) const VACANT: u32 = u32::MAX;
/// An agent stands on the cell. Any other value is the slot of the leading claimant.
pub(crate) const OCCUPIED: u32 = u32::MAX - 1;

/// What an agent brings to choosing a cell, copied so that agents can choose in the order of
/// their homes and read their own records in order.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Seeker {
    slot: u32,
    id: u32,
    home: u32,
    vision: u32,
    /// The cell the agent chose.
    target: u32,
}

impl Seeker {
    /// The cell the agent claims: home if a firm hired it.
    fn aim(&self, employed: &[bool]) -> u32 {
        let works = employed.get(self.slot as usize).is_some_and(|&works| works);
        if works { self.home } else { self.target }
    }
}

/// Every stock of goods, capital, money, and debt, by who holds it.
#[derive(Clone, Copy, Debug, Default)]
struct Ledger {
    land: Basket,
    hands: Basket,
    stocks: Basket,
    materials: Basket,
    capital: u64,
    /// Money of agents, then of firms.
    cash: [u64; 2],
    treasury: u64,
    bank: Bank,
    debt: u64,
    deposits: u64,
}

/// One independent economy.
#[derive(Clone, Debug)]
pub struct Simulation {
    pub(crate) config: Config,
    pub(crate) tick: u32,
    /// Identities given out so far.
    pub(crate) identities: u32,
    /// Sugar, then spice, on every cell.
    pub(crate) land: [Vec<u32>; 2],
    pub(crate) capacities: [Vec<u32>; 2],
    /// Living agents, sorted by identity.
    pub(crate) agents: Vec<Agent>,
    /// Per cell: `VACANT`, `OCCUPIED`, or within a step the slot of a claimant or occupant.
    pub(crate) sites: Vec<u32>,
    /// Per good and cell: the units an agent can come for, while agents choose. Cells under an
    /// agent show none, and home is always at least as good as a farther cell without units.
    pub(crate) view: [Vec<u32>; 2],
    /// Per agent slot: the cell proposed this tick, and once claims are settled, the cell the
    /// agent ends on.
    pub(crate) proposals: Vec<u32>,
    /// Per agent slot: what the agent harvested this tick, until it eats.
    pub(crate) harvests: Vec<[u32; 2]>,
    /// Everyone in the order of the blocks of cells they live in, while agents choose. Agents who
    /// look at the same cells then do so one after another.
    pub(crate) seekers: Vec<Seeker>,
    /// Per block of cells: agents living in it, then where its seekers start.
    pub(crate) blocks: Vec<u32>,
    /// Wage and firm of every bid for a worker, best first.
    pub(crate) bids: Vec<Order>,
    /// Least wage and rank of everyone looking for work, best first.
    pub(crate) asks: Vec<Order>,
    /// Per firm: goods it had when the auctions began.
    pub(crate) offered: Vec<u64>,
    /// Orders for each good.
    pub(crate) books: [Book; 2],
    /// Bids with the asks they meet, in an auction.
    pub(crate) matches: Vec<(Order, Order)>,
    /// This tick's actions with their agents, sorted by identity.
    pub(crate) wishes: Vec<(u32, Action)>,
    /// Per agent slot: weight of money and markup during the auctions.
    pub(crate) terms: Vec<[u32; 2]>,
    /// Money the government holds.
    pub(crate) treasury: u64,
    pub(crate) firms: Vec<Firm>,
    pub(crate) bank: Bank,
    /// Money paid per unit of each good when it was last sold, falling while none is. Zero
    /// before the first sale, and in a world without firms.
    pub(crate) prices: Basket,
    /// Firms in this tick's order of precedence.
    pub(crate) turns: Vec<u32>,
    /// Per firm: workers this tick.
    pub(crate) crews: Vec<u64>,
    /// Per agent slot before the dead leave: whether the agent works for a firm this tick. Empty
    /// in a world without firms.
    pub(crate) employed: Vec<bool>,
    /// Estates of this tick's dead, sorted by identity.
    pub(crate) estates: Vec<Estate>,
    /// Draw and slot of every agent, highest first, while neighbors deal with each other.
    pub(crate) order: Vec<(u64, u32)>,
    /// Per agent slot: its place in `order`, as of the last call to `number`.
    pub(crate) ranks: Vec<u32>,
    /// Per agent slot: whether the agent became a parent this tick.
    pub(crate) mated: Vec<bool>,
    /// As of the last audit.
    ledger: Ledger,
}

impl Simulation {
    /// Found a world: full land, equal endowments, seeded places and traits.
    ///
    /// # Errors
    ///
    /// Refuses a configuration outside the limits.
    pub fn new(config: Config) -> Result<Self, Error> {
        config.validate()?;
        let draws = Draws(config.seed);
        let found = |(id, position)| {
            let lifespan = draws.within(Purpose::Lifespan, id, config.lifespan);
            let age = if config.mixed_ages { draws.below(Purpose::Age, id, lifespan) } else { 0 };
            Agent {
                id,
                position,
                vision: draws.within(Purpose::Vision, id, config.vision),
                metabolism: [
                    draws.within(Purpose::Metabolism, id, config.metabolism),
                    config.spice.map_or(0, |range| draws.within(Purpose::Spice, id, range)),
                ],
                born: -i32::try_from(age).expect("lifespans are limited"),
                lifespan,
                wealth: [config.wealth.into(), config.spice.map_or(0, |_| config.wealth.into())],
                cash: config.cash.into(),
                deposit: 0,
                income: 0,
                origin: None,
            }
        };
        let agents = (0..).zip(Terrain::placements(&config)).map(found).collect();
        let capacities = Terrain::capacities(&config);
        let firms = config.industry.map_or(Vec::new(), |industry| {
            let found = |owner| Firm {
                owner: Some(owner),
                cash: industry.cash.into(),
                capital: industry.capital.into(),
                ..Firm::default()
            };
            (0..industry.firms).map(found).collect()
        });
        let vault = config.credit.map_or(0, |credit| credit.reserve.into());
        let state = State {
            tick: 0,
            identities: config.agents,
            treasury: 0,
            bank: Bank { vault, deficit: 0 },
            prices: [0; 2],
            land: capacities.clone(),
            agents,
            firms,
        };
        Ok(Self::assemble(config, capacities, state))
    }

    /// Index a validated state.
    pub(crate) fn assemble(config: Config, capacities: [Vec<u32>; 2], state: State) -> Self {
        let State { tick, identities, treasury, bank, prices, land, agents, firms } = state;
        let mut sites = vec![VACANT; land[0].len()];
        for agent in &agents {
            let site = &mut sites[agent.position as usize];
            assert_eq!(*site, VACANT, "two agents share a cell");
            *site = OCCUPIED;
        }
        let mut simulation = Self {
            proposals: Vec::with_capacity(agents.len()),
            harvests: Vec::with_capacity(agents.len()),
            seekers: Vec::with_capacity(agents.len()),
            blocks: Vec::new(),
            config,
            tick,
            identities,
            land,
            capacities,
            agents,
            sites,
            view: Default::default(),
            bids: Vec::new(),
            asks: Vec::new(),
            offered: Vec::new(),
            books: Default::default(),
            matches: Vec::new(),
            wishes: Vec::new(),
            terms: Vec::new(),
            treasury,
            firms,
            bank,
            prices,
            turns: Vec::new(),
            crews: Vec::new(),
            employed: Vec::new(),
            estates: Vec::new(),
            order: Vec::new(),
            ranks: Vec::new(),
            mated: Vec::new(),
            ledger: Ledger::default(),
        };
        simulation.ledger = simulation.count();
        simulation
    }

    /// Configuration this world was founded with, and the policy now in force.
    #[must_use]
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Completed ticks.
    #[must_use]
    pub fn tick(&self) -> u32 {
        self.tick
    }

    /// Money the government holds.
    #[must_use]
    pub fn treasury(&self) -> u64 {
        self.treasury
    }

    /// All firms, in the order of their numbers. The first good is made by the first of them.
    #[must_use]
    pub fn firms(&self) -> &[Firm] {
        &self.firms
    }

    /// The bank's account, empty in a world without one.
    #[must_use]
    pub fn bank(&self) -> Bank {
        self.bank
    }

    /// What firms expect a unit of each good to sell for. Zero before the first sale, and in a
    /// world without firms.
    #[must_use]
    pub fn prices(&self) -> Basket {
        self.prices
    }

    /// Living agents, sorted by identity.
    #[must_use]
    pub fn agents(&self) -> &[Agent] {
        &self.agents
    }

    /// Sugar, then spice, on every cell in row-major order. Spice is empty in a world without it.
    #[must_use]
    pub fn land(&self) -> &[Vec<u32>; 2] {
        &self.land
    }

    /// Capacities of the land, in the same arrangement.
    #[must_use]
    pub fn capacities(&self) -> &[Vec<u32>; 2] {
        &self.capacities
    }

    /// The random value that decides something about an agent in the coming tick.
    #[must_use]
    pub fn draw(&self, purpose: Purpose, id: u32) -> u64 {
        Draws(self.config.seed).value(purpose, self.tick, id)
    }

    /// Advance one tick in which everyone follows the built-in rule. The shock removes up to that
    /// much of each good from every cell first.
    ///
    /// # Errors
    ///
    /// Refuses a shock above the peak capacity, a tick past `Config::TICKS_MAX`, and a tick
    /// that could run out of identities.
    pub fn step(&mut self, shock: u32) -> Result<Flows, Error> {
        self.act(shock, &[], &Alone)
    }

    /// Advance one tick with one action per living agent, in the order of `agents`. No actions
    /// at all leave everyone to the built-in rule. The workers share what can be done at once.
    ///
    /// # Errors
    ///
    /// Refuses what `step` refuses, and any action an agent cannot take.
    #[instrument(
        name = "step",
        level = "debug",
        skip(self, actions, workers),
        fields(
            tick = self.tick,
            population = self.agents.len(),
            deaths = field::Empty,
            births = field::Empty,
            deals = field::Empty,
        )
    )]
    pub fn act(
        &mut self,
        shock: u32,
        actions: &[Action],
        workers: &dyn Workers,
    ) -> Result<Flows, Error> {
        if shock > self.config.capacity {
            return Err(Error::Step("shock exceeds the peak capacity"));
        }
        if self.tick >= Config::TICKS_MAX {
            return Err(Error::Step("the world has reached its last tick"));
        }
        if self.config.fertility.is_some() && self.identities > u32::MAX - self.config.cells() {
            return Err(Error::Step("identities are exhausted"));
        }
        self.check_actions(actions)?;
        self.wishes.clear();
        self.wishes.extend(self.agents.iter().map(|agent| agent.id).zip(actions.iter().copied()));
        let next = self.tick + 1;
        let mut flows = Flows::default();
        self.renew(shock, &mut flows);
        self.propose(actions, workers);
        // Without people, firms stand still.
        if let Some(industry) = self.config.industry.filter(|_| !self.agents.is_empty()) {
            self.employ(industry, actions, workers, &mut flows);
        }
        self.claim();
        self.settle(next, &mut flows);
        if !self.estates.is_empty() {
            self.bequeath(&mut flows);
        }
        if flows.deaths > 0 {
            self.succeed();
        }
        self.treasury += flows.money.estate_tax + flows.money.escheated;
        if self.config.trade > 0 || self.config.fertility.is_some() {
            self.meet(next, &mut flows);
        }
        if let Some(market) = self.config.market {
            self.exchange(market, workers, &mut flows);
            self.treasury += flows.money.sales_tax;
        }
        if let Some(industry) = self.config.industry.filter(|_| !self.agents.is_empty()) {
            self.reckon(industry, &mut flows);
            if industry.patience > 0 {
                self.found(industry, next, &mut flows);
            }
        }
        if self.config.government.as_ref().is_some_and(|g| next.is_multiple_of(g.period)) {
            self.govern(&mut flows);
        }
        self.audit(&flows);
        self.tick = next;
        Span::current()
            .record("deaths", flows.deaths)
            .record("births", flows.births)
            .record("deals", flows.deals);
        if flows.deaths > 0 && self.agents.is_empty() {
            info!(tick = self.tick, "population extinct");
        }
        Ok(flows)
    }

    #[instrument(level = "trace", skip_all)]
    fn renew(&mut self, shock: u32, flows: &mut Flows) {
        for (good, land) in self.land.iter_mut().enumerate() {
            for (units, &capacity) in land.iter_mut().zip(&self.capacities[good]) {
                let destroyed = shock.min(*units);
                let kept = *units - destroyed;
                let regrown = self.config.regrowth.min(capacity - kept);
                *units = kept + regrown;
                flows.destroyed[good] += u64::from(destroyed);
                flows.regenerated[good] += u64::from(regrown);
            }
        }
    }

    /// Everyone without a path chooses from the same image of the world.
    #[instrument(level = "trace", skip_all)]
    fn propose(&mut self, actions: &[Action], workers: &dyn Workers) {
        for (view, land) in self.view.iter_mut().zip(&self.land) {
            let cells = self.sites.iter().zip(land);
            view.clear();
            view.extend(cells.map(|(&site, &units)| if site == OCCUPIED { 0 } else { units }));
        }
        self.sort_seekers();
        let directions = Draws(self.config.seed).stream(Purpose::Direction);
        let mut proposals = std::mem::take(&mut self.proposals);
        let parts = split(workers, self.seekers.len(), |part| {
            let choose = |&seeker: &Seeker| {
                let slot = seeker.slot as usize;
                match actions.get(slot).and_then(|action| action.path) {
                    Some(path) => {
                        let agent = &self.agents[slot];
                        self.destination(agent, path).expect("checked before the tick")
                    }
                    None => self.choose(seeker, directions),
                }
            };
            self.seekers[part].iter().map(choose).collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
        proposals.clear();
        proposals.resize(self.agents.len(), 0);
        for (seeker, target) in self.seekers.iter_mut().zip(parts.into_iter().flatten()) {
            seeker.target = target;
            proposals[seeker.slot as usize] = target;
        }
        self.proposals = proposals;
    }

    /// List everyone by the block of cells their home is in, and by slot within a block.
    fn sort_seekers(&mut self) {
        // About eight agents to a block, and at most 2^16 blocks, so that counting them is cheap.
        let blocks_log = self.agents.len().max(1).ilog2().saturating_sub(3).min(16);
        let shift = self.config.cells().ilog2().saturating_sub(blocks_log);
        let block = |agent: &Agent| (agent.position >> shift) as usize;
        let Self { agents, seekers, blocks, .. } = self;
        blocks.clear();
        blocks.resize(((self.config.cells() - 1) >> shift) as usize + 1, 0);
        for agent in agents.iter() {
            blocks[block(agent)] += 1;
        }
        // Each block now holds the number of agents before it.
        let mut before = 0;
        for count in blocks.iter_mut() {
            (before, *count) = (before + *count, before);
        }
        seekers.clear();
        seekers.resize(agents.len(), Seeker::default());
        for (slot, agent) in (0..).zip(agents.iter()) {
            let next = &mut blocks[block(agent)];
            let (id, home, vision) = (agent.id, agent.position, agent.vision);
            seekers[*next as usize] = Seeker { slot, id, home, vision, target: home };
            *next += 1;
        }
    }

    /// The place of each direction in this agent's order for this tick, or the same for all.
    fn turns_of_directions(&self, directions: Stream, id: u32) -> [u64; 4] {
        if self.config.ties == Ties::Index {
            return [0; 4];
        }
        let draw = directions.value(self.tick, id);
        let lots = [0, 1, 2, 3].map(|direction| (draw >> (16 * direction) & 0xffff, direction));
        lots.map(|lot| lots.iter().map(|other| u64::from(*other < lot)).sum())
    }

    /// The cell the rule picks among home and the visible free cells.
    fn choose(&self, seeker: Seeker, directions: Stream) -> u32 {
        const SITE_BITS: u32 = Config::CELLS_MAX.ilog2();
        const TURN_BITS: u32 = SITE_BITS + 2;
        const ORDER_BITS: u32 = TURN_BITS + Config::VISION_MAX.ilog2() + 1;
        const ORDER: u64 = (1 << ORDER_BITS) - 1;
        const SITE: u64 = (1 << SITE_BITS) - 1;
        const { assert!(ORDER_BITS + Config::CAPACITY_MAX.ilog2() < u64::BITS) };
        // Nearer cells, then earlier directions, and then lower indexes break ties. Flipping the
        // bits turns the order round.
        let turns = self.turns_of_directions(directions, seeker.id);
        // The fields do not overlap, so each direction's part can be flipped once.
        let flipped = turns.map(|turn| ORDER ^ turn << SITE_BITS);
        let order = |direction: u32, distance: u32, site: u32| {
            flipped[direction as usize] ^ (u64::from(distance) << TURN_BITS | u64::from(site))
        };
        let home = seeker.home;
        // Folding keeps the four rays four plain loops. Pulling cells one by one is much slower.
        let sight = self.config.sight(home, seeker.vision);
        let best = if self.config.spice.is_none() {
            // One number compares without branches.
            let score = |units: &[Vec<u32>; 2], direction, distance, site| {
                u64::from(units[0][site as usize]) << ORDER_BITS | order(direction, distance, site)
            };
            sight.fold(score(&self.land, 0, 0, home), |best, (direction, distance, site)| {
                best.max(score(&self.view, direction, distance, site))
            })
        } else {
            // A unit is worth its metabolism over the stock: the marginal rate of substitution.
            let agent = &self.agents[seeker.slot as usize];
            let weights = [0, 1].map(|good| {
                u128::from(agent.metabolism[good]) * u128::from(agent.wealth[1 - good])
            });
            let score = |units: &[Vec<u32>; 2], direction, distance, site| {
                let [sugar, spice] =
                    [0, 1].map(|good| weights[good] * u128::from(units[good][site as usize]));
                (sugar + spice, order(direction, distance, site))
            };
            let first = score(&self.land, 0, 0, home);
            let best = sight.fold(first, |best, (direction, distance, site)| {
                best.max(score(&self.view, direction, distance, site))
            });
            best.1
        };
        u32::try_from(!best & SITE).expect("a cell index")
    }

    /// The best claim on each cell stands: the highest priority, then the larger identity. Claims
    /// go by home, and the map holds the place of the leading claimant among the seekers, so that
    /// rivals for a cell are looked up near each other.
    #[instrument(level = "trace", skip_all)]
    fn claim(&mut self) {
        let priorities = Draws(self.config.seed).stream(Purpose::Priority);
        let priority = |seeker: &Seeker| (priorities.value(self.tick, seeker.id), seeker.id);
        for (place, seeker) in (0_u32..).zip(&self.seekers) {
            let target = seeker.aim(&self.employed);
            if target == seeker.home {
                continue;
            }
            let leader = self.sites[target as usize];
            assert_ne!(leader, OCCUPIED, "an agent chose an occupied cell");
            if leader == VACANT || priority(seeker) > priority(&self.seekers[leader as usize]) {
                self.sites[target as usize] = place;
            }
        }
    }

    /// Move the winners, then harvest, metabolize, and take away the dead.
    #[instrument(level = "trace", skip_all)]
    fn settle(&mut self, next: u32, flows: &mut Flows) {
        let Self { config, land, agents, sites, seekers, proposals, harvests, estates, .. } = self;
        let employed = &self.employed;
        assert_eq!(agents.len(), seekers.len());
        assert!(estates.is_empty(), "the last tick settled its estates");
        let goods = config.goods();
        // By home first, where the map is: move, and harvest unless employed.
        harvests.clear();
        harvests.resize(agents.len(), [0; 2]);
        for (place, seeker) in (0_u32..).zip(seekers.iter()) {
            let (slot, target) = (seeker.slot as usize, seeker.aim(employed));
            let mut cell = seeker.home;
            if target != cell && sites[target as usize] == place {
                sites[cell as usize] = VACANT;
                sites[target as usize] = OCCUPIED;
                cell = target;
            }
            proposals[slot] = cell;
            if !employed.get(slot).is_some_and(|&works| works) {
                for good in 0..goods {
                    harvests[slot][good] = std::mem::take(&mut land[good][cell as usize]);
                }
            }
        }
        // Then by identity, where the agents are.
        let mut arrivals = proposals.iter().zip(harvests.iter());
        agents.retain_mut(|agent| {
            let (&cell, harvest) = arrivals.next().expect("one arrival per agent");
            agent.position = cell;
            let mut survives = agent.age(next) < agent.lifespan;
            for good in 0..goods {
                let harvest = u64::from(harvest[good]);
                let held = agent.wealth[good] + harvest;
                let eaten = held.min(agent.metabolism[good].into());
                agent.wealth[good] = held - eaten;
                flows.harvested[good] += harvest;
                flows.consumed[good] += eaten;
                survives &= held > eaten;
            }
            if !survives {
                sites[agent.position as usize] = VACANT;
                flows.deaths += 1;
                // The bank pays the deposits of the dead into their estates.
                flows.money.withdrawn += agent.deposit;
                agent.cash += std::mem::take(&mut agent.deposit);
                if config.inheritance {
                    estates.push(Estate::of(agent));
                } else {
                    flows.money.abandon(agent.cash, config.government.is_some());
                    for good in 0..goods {
                        flows.expired[good] += agent.wealth[good];
                    }
                }
            }
            survives
        });
    }

    /// Let neighbors trade and have children, with every occupant's slot on the map.
    fn meet(&mut self, next: u32, flows: &mut Flows) {
        for (slot, agent) in (0_u32..).zip(&self.agents) {
            self.sites[agent.position as usize] = slot;
        }
        if self.config.trade > 0 {
            self.trade(flows);
        }
        if let Some(ages) = self.config.fertility {
            self.breed(ages, next, flows);
        }
        for agent in &self.agents {
            self.sites[agent.position as usize] = OCCUPIED;
        }
    }

    /// Rank everyone by draw. Slots follow identities, so the later-born wins an equal draw.
    pub(crate) fn rank(&mut self, purpose: Purpose) {
        let draws = Draws(self.config.seed).stream(purpose);
        self.order.clear();
        self.order.extend(
            (0_u32..)
                .zip(&self.agents)
                .map(|(slot, agent)| (draws.value(self.tick, agent.id), slot)),
        );
        self.order.sort_unstable_by_key(|&rank| Reverse(rank));
    }

    /// Note everyone's place in the order.
    pub(crate) fn number(&mut self) {
        self.ranks.resize(self.agents.len(), 0);
        for (rank, &(_, slot)) in (0..).zip(&self.order) {
            self.ranks[slot as usize] = rank;
        }
    }

    /// Recount everything, and reconcile each account on its own with the recorded flows.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn audit(&mut self, flows: &Flows) {
        let (opening, closing, money) = (self.ledger, self.count(), &flows.money);
        for good in 0..2 {
            assert_eq!(
                opening.land[good] + flows.regenerated[good],
                closing.land[good] + flows.destroyed[good] + flows.harvested[good],
                "land does not reconcile for good {good}: {flows:?}"
            );
            assert_eq!(
                opening.hands[good]
                    + flows.harvested[good]
                    + flows.supplied[good]
                    + flows.refunded[good]
                    + flows.returned[good],
                closing.hands[good]
                    + flows.consumed[good]
                    + flows.expired[good]
                    + flows.staked[good]
                    + flows.delivered[good],
                "hands do not reconcile for good {good}: {flows:?}"
            );
            assert_eq!(
                opening.stocks[good] + flows.produced[good],
                closing.stocks[good]
                    + flows.supplied[good]
                    + flows.invested[good]
                    + flows.refunded[good]
                    + flows.wholesale[good],
                "firms' stocks do not reconcile for good {good}: {flows:?}"
            );
            assert_eq!(
                opening.materials[good] + flows.delivered[good] + flows.wholesale[good],
                closing.materials[good] + flows.used[good] + flows.returned[good],
                "materials do not reconcile for good {good}: {flows:?}"
            );
        }
        let duties = money.sales_tax + money.income_tax + money.wealth_tax + money.estate_tax;
        let receipts = duties + money.escheated;
        let earned = money.wages + money.dividends + money.distributed;
        let accounts = [
            (
                "capital",
                opening.capital + flows.invested.iter().chain(&flows.staked).sum::<u64>(),
                closing.capital + flows.worn + flows.scrapped + flows.razed,
            ),
            (
                "cash",
                opening.cash[0]
                    + money.transferred
                    + earned
                    + money.refunded
                    + money.withdrawn
                    + money.purchases,
                closing.cash[0]
                    + receipts
                    + money.lost
                    + money.takings
                    + money.staked
                    + money.deposited,
            ),
            (
                "the treasury",
                opening.treasury + receipts + money.issued,
                closing.treasury + money.transferred,
            ),
            (
                "firms' cash",
                opening.cash[1] + money.takings + money.lent + money.staked,
                closing.cash[1]
                    + money.wages
                    + money.dividends
                    + money.interest
                    + money.repaid
                    + money.refunded
                    + money.purchases,
            ),
            (
                "the vault",
                opening.bank.vault + money.interest,
                closing.bank.vault + money.distributed + money.covered + money.deposit_interest,
            ),
            (
                "deposits",
                opening.deposits + money.deposited + money.deposit_interest,
                closing.deposits + money.withdrawn,
            ),
            (
                "the bank's deficit",
                opening.bank.deficit + money.defaulted,
                closing.bank.deficit + money.covered,
            ),
            ("debt", opening.debt + money.lent, closing.debt + money.repaid + money.defaulted),
        ];
        for (account, sources, uses) in accounts {
            assert_eq!(sources, uses, "{account} does not reconcile: {flows:?}");
        }
        self.ledger = closing;
    }

    fn count(&self) -> Ledger {
        let sum = |land: &Vec<u32>| land.iter().map(|&units| u64::from(units)).sum();
        let mut ledger = Ledger {
            land: self.land.each_ref().map(sum),
            treasury: self.treasury,
            bank: self.bank,
            ..Ledger::default()
        };
        for agent in &self.agents {
            ledger.hands[0] += agent.wealth[0];
            ledger.hands[1] += agent.wealth[1];
            ledger.cash[0] += agent.cash;
            ledger.deposits += agent.deposit;
        }
        let goods = self.config.goods();
        for (number, firm) in self.firms.iter().enumerate() {
            ledger.stocks[number % goods] += firm.stock;
            ledger.materials[(number + 1) % goods] += firm.materials;
            ledger.capital += firm.capital;
            ledger.cash[1] += firm.cash;
            ledger.debt += firm.debt;
        }
        ledger
    }
}

/// What changes from tick to tick, apart from the policy in the configuration.
pub(crate) struct State {
    pub(crate) tick: u32,
    pub(crate) identities: u32,
    pub(crate) treasury: u64,
    pub(crate) bank: Bank,
    pub(crate) prices: Basket,
    pub(crate) land: [Vec<u32>; 2],
    pub(crate) agents: Vec<Agent>,
    pub(crate) firms: Vec<Firm>,
}
