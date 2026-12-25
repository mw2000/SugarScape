use std::cmp::Reverse;

use tracing::{Span, field, info, instrument};

use crate::draws::{Draws, Purpose};
use crate::family::Estate;
use crate::terrain::Terrain;
use crate::{Agent, Basket, Config, Error, Flows};

/// Nobody stands on the cell and nobody has claimed it.
pub(crate) const VACANT: u32 = u32::MAX;
/// An agent stands on the cell. Any other value is the slot of the leading claimant.
const OCCUPIED: u32 = u32::MAX - 1;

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
    /// Per agent slot: the cell proposed this tick.
    proposals: Vec<u32>,
    /// Highest price and slot of every buyer, best first, during an auction.
    pub(crate) bids: Vec<(u64, u32)>,
    /// Lowest price and slot of every seller, best first, during an auction.
    pub(crate) asks: Vec<(u64, u32)>,
    /// Money the government holds.
    pub(crate) treasury: u64,
    /// Estates of this tick's dead, sorted by identity.
    pub(crate) estates: Vec<Estate>,
    /// Draw and slot of every agent, highest first, while neighbors deal with each other.
    pub(crate) order: Vec<(u64, u32)>,
    /// Per agent slot: whether the agent became a parent this tick.
    pub(crate) mated: Vec<bool>,
    /// All goods on land and in hands, as of the last audit.
    stock: [Basket; 2],
    /// All money in hands, as of the last audit.
    cash: u64,
    /// Money in the treasury, as of the last audit.
    reserve: u64,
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
        let agents = (0..)
            .zip(Terrain::placements(&config))
            .map(|(id, position)| Agent {
                id,
                position,
                vision: draws.within(Purpose::Vision, id, config.vision),
                metabolism: [
                    draws.within(Purpose::Metabolism, id, config.metabolism),
                    config.spice.map_or(0, |range| draws.within(Purpose::Spice, id, range)),
                ],
                born: 0,
                lifespan: draws.within(Purpose::Lifespan, id, config.lifespan),
                wealth: [config.wealth.into(), config.spice.map_or(0, |_| config.wealth.into())],
                cash: config.cash.into(),
                income: 0,
                origin: None,
            })
            .collect();
        let capacities = Terrain::capacities(&config);
        let identities = config.agents;
        Ok(Self::assemble(config, 0, identities, 0, capacities.clone(), capacities, agents))
    }

    /// Index a validated state.
    pub(crate) fn assemble(
        config: Config,
        tick: u32,
        identities: u32,
        treasury: u64,
        land: [Vec<u32>; 2],
        capacities: [Vec<u32>; 2],
        agents: Vec<Agent>,
    ) -> Self {
        let mut sites = vec![VACANT; land[0].len()];
        for agent in &agents {
            let site = &mut sites[agent.position as usize];
            assert_eq!(*site, VACANT, "two agents share a cell");
            *site = OCCUPIED;
        }
        let mut simulation = Self {
            proposals: Vec::with_capacity(agents.len()),
            config,
            tick,
            identities,
            land,
            capacities,
            agents,
            sites,
            bids: Vec::new(),
            asks: Vec::new(),
            treasury,
            estates: Vec::new(),
            order: Vec::new(),
            mated: Vec::new(),
            stock: [[0; 2]; 2],
            cash: 0,
            reserve: treasury,
        };
        simulation.stock = simulation.count();
        simulation.cash = simulation.count_cash();
        simulation
    }

    /// Configuration this world was founded with.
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

    /// Advance one tick. The shock removes up to that much of each good from every cell
    /// first.
    ///
    /// # Errors
    ///
    /// Refuses a shock above the peak capacity, a tick past `Config::TICKS_MAX`, and a tick
    /// that could run out of identities.
    #[instrument(
        level = "debug",
        skip(self),
        fields(
            tick = self.tick,
            population = self.agents.len(),
            deaths = field::Empty,
            births = field::Empty,
            deals = field::Empty,
        )
    )]
    pub fn step(&mut self, shock: u32) -> Result<Flows, Error> {
        if shock > self.config.capacity {
            return Err(Error::Step("shock exceeds the peak capacity"));
        }
        if self.tick >= Config::TICKS_MAX {
            return Err(Error::Step("the world has reached its last tick"));
        }
        if self.config.fertility.is_some() && self.identities > u32::MAX - self.config.cells() {
            return Err(Error::Step("identities are exhausted"));
        }
        let next = self.tick + 1;
        let mut flows = Flows::default();
        self.renew(shock, &mut flows);
        self.propose();
        self.settle(next, &mut flows);
        if !self.estates.is_empty() {
            self.bequeath(&mut flows);
        }
        self.treasury += flows.money.estate_tax + flows.money.escheated;
        if self.config.trade > 0 || self.config.fertility.is_some() {
            self.meet(next, &mut flows);
        }
        if let Some(market) = self.config.market {
            self.exchange(market, &mut flows);
            self.treasury += flows.money.sales_tax;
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

    /// Everyone chooses from the same image of the world; the best claim on a cell stands.
    #[instrument(level = "trace", skip_all)]
    fn propose(&mut self) {
        self.proposals.clear();
        for (slot, agent) in (0_u32..).zip(&self.agents) {
            let target = if self.config.spice.is_none() {
                self.best_site(agent, |site| self.land[0][site])
            } else {
                // A unit is worth its metabolism over the stock: the marginal rate of substitution.
                let [sugar, spice] = [0, 1].map(|good| {
                    u128::from(agent.metabolism[good]) * u128::from(agent.wealth[1 - good])
                });
                self.best_site(agent, |site| {
                    sugar * u128::from(self.land[0][site]) + spice * u128::from(self.land[1][site])
                })
            };
            self.proposals.push(target);
            if target == agent.position {
                continue;
            }
            let claim = self.sites[target as usize];
            assert_ne!(claim, OCCUPIED, "an agent chose an occupied cell");
            // Slots follow identities, so a later claimant also wins an equal priority.
            if claim == VACANT
                || self.draw(Purpose::Priority, agent.id)
                    >= self.draw(Purpose::Priority, self.agents[claim as usize].id)
            {
                self.sites[target as usize] = slot;
            }
        }
    }

    /// Most valuable, then nearest, then lowest index, among home and visible free cells.
    fn best_site<V: Ord>(&self, agent: &Agent, value: impl Fn(usize) -> V) -> u32 {
        let (width, height) = (self.config.width, self.config.height);
        let home = agent.position;
        let (x, y) = (home % width, home / width);
        let mut best = (value(home as usize), Reverse(0), Reverse(home));
        // Cells before the edge, cells in the ring, index stride, and whether indexes grow.
        let rays = [
            (x, width, 1, false),
            (width - 1 - x, width, 1, true),
            (y, height, width, false),
            (height - 1 - y, height, width, true),
        ];
        for (edge, ring, stride, forward) in rays {
            let reach = if self.config.torus { ring - 1 } else { edge };
            for distance in 1..=agent.vision.min(reach) {
                let (cells, ahead) = if distance <= edge {
                    (distance, forward)
                } else {
                    (ring - distance, !forward)
                };
                let site = if ahead { home + cells * stride } else { home - cells * stride };
                if self.sites[site as usize] != OCCUPIED {
                    best = best.max((value(site as usize), Reverse(distance), Reverse(site)));
                }
            }
        }
        best.2.0
    }

    /// Move the winners, then harvest, metabolize, and take away the dead.
    #[instrument(level = "trace", skip_all)]
    fn settle(&mut self, next: u32, flows: &mut Flows) {
        let Self { config, land, agents, sites, proposals, estates, .. } = self;
        assert_eq!(agents.len(), proposals.len());
        assert!(estates.is_empty(), "the last tick settled its estates");
        let goods = config.goods();
        let mut claims = (0_u32..).zip(proposals.iter());
        agents.retain_mut(|agent| {
            let (slot, &target) = claims.next().expect("one proposal per agent");
            if sites[target as usize] == slot {
                sites[agent.position as usize] = VACANT;
                sites[target as usize] = OCCUPIED;
                agent.position = target;
            }
            let mut survives = next - agent.born < agent.lifespan;
            for good in 0..goods {
                let harvest = u64::from(std::mem::take(&mut land[good][agent.position as usize]));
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
        let draws = Draws(self.config.seed);
        self.order.clear();
        self.order.extend(
            (0_u32..)
                .zip(&self.agents)
                .map(|(slot, agent)| (draws.value(purpose, self.tick, agent.id), slot)),
        );
        self.order.sort_unstable_by_key(|&rank| Reverse(rank));
    }

    /// Recount everything, reconcile land and hands with the flows of each good, and hands and
    /// treasury with the flows of money, each on its own.
    #[instrument(level = "trace", skip_all)]
    fn audit(&mut self, flows: &Flows) {
        let closing = self.count();
        for good in 0..2 {
            let [land, hands] = [0, 1].map(|account: usize| self.stock[account][good]);
            assert_eq!(
                land + flows.regenerated[good],
                closing[0][good] + flows.destroyed[good] + flows.harvested[good],
                "land does not reconcile for good {good}: {flows:?}"
            );
            assert_eq!(
                hands + flows.harvested[good],
                closing[1][good] + flows.consumed[good] + flows.expired[good],
                "hands do not reconcile for good {good}: {flows:?}"
            );
        }
        self.stock = closing;

        let (cash, money) = (self.count_cash(), &flows.money);
        let duties = money.sales_tax + money.income_tax + money.wealth_tax + money.estate_tax;
        let receipts = duties + money.escheated;
        assert_eq!(
            self.cash + money.transferred,
            cash + receipts + money.lost,
            "cash does not reconcile: {flows:?}"
        );
        assert_eq!(
            self.reserve + receipts + money.issued,
            self.treasury + money.transferred,
            "the treasury does not reconcile: {flows:?}"
        );
        (self.cash, self.reserve) = (cash, self.treasury);
    }

    fn count_cash(&self) -> u64 {
        self.agents.iter().map(|agent| agent.cash).sum()
    }

    /// Goods on land, then in hands.
    fn count(&self) -> [Basket; 2] {
        let mut hands = [0; 2];
        for agent in &self.agents {
            for (total, held) in hands.iter_mut().zip(agent.wealth) {
                *total += held;
            }
        }
        [self.land.each_ref().map(|land| land.iter().map(|&units| u64::from(units)).sum()), hands]
    }
}
