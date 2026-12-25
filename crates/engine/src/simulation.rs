use std::cmp::Reverse;

use tracing::{Span, field, info, instrument};

use crate::draws::{Draws, Purpose};
use crate::terrain::Terrain;
use crate::{Agent, Config, Error, Flows};

/// Nobody stands on the cell and nobody has claimed it.
const VACANT: u32 = u32::MAX;
/// An agent stands on the cell. Any other value is the slot of the leading claimant.
const OCCUPIED: u32 = u32::MAX - 1;

/// One independent economy.
#[derive(Clone, Debug)]
pub struct Simulation {
    pub(crate) config: Config,
    pub(crate) tick: u32,
    pub(crate) sugar: Vec<u32>,
    pub(crate) capacities: Vec<u32>,
    /// Living agents, sorted by identity.
    pub(crate) agents: Vec<Agent>,
    /// Per cell: `VACANT`, `OCCUPIED`, or a claim that lives only within a step.
    sites: Vec<u32>,
    /// Per agent slot: the cell proposed this tick.
    proposals: Vec<u32>,
    /// All sugar on land and in hands, as of the last audit.
    stock: u64,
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
                metabolism: draws.within(Purpose::Metabolism, id, config.metabolism),
                wealth: config.wealth.into(),
            })
            .collect();
        let capacities = Terrain::capacities(&config);
        Ok(Self::assemble(config, 0, capacities.clone(), capacities, agents))
    }

    /// Index a validated state.
    pub(crate) fn assemble(
        config: Config,
        tick: u32,
        sugar: Vec<u32>,
        capacities: Vec<u32>,
        agents: Vec<Agent>,
    ) -> Self {
        let mut sites = vec![VACANT; sugar.len()];
        for agent in &agents {
            let site = &mut sites[agent.position as usize];
            assert_eq!(*site, VACANT, "two agents share a cell");
            *site = OCCUPIED;
        }
        let proposals = Vec::with_capacity(agents.len());
        let mut simulation =
            Self { config, tick, sugar, capacities, agents, sites, proposals, stock: 0 };
        simulation.stock = simulation.count();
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

    /// Living agents, sorted by identity.
    #[must_use]
    pub fn agents(&self) -> &[Agent] {
        &self.agents
    }

    /// Sugar on every cell, in row-major order.
    #[must_use]
    pub fn sugar(&self) -> &[u32] {
        &self.sugar
    }

    /// Capacity of every cell, in row-major order.
    #[must_use]
    pub fn capacities(&self) -> &[u32] {
        &self.capacities
    }

    /// Precedence of an agent in this tick's conflicts. The highest wins.
    #[must_use]
    pub fn priority(&self, id: u32) -> u64 {
        Draws(self.config.seed).value(Purpose::Priority, self.tick, id)
    }

    /// Advance one tick. The shock removes up to that much sugar from every cell first.
    ///
    /// # Errors
    ///
    /// Refuses a shock above the peak capacity, and the tick after `u32::MAX`.
    #[instrument(
        level = "debug",
        skip(self),
        fields(tick = self.tick, population = self.agents.len(), deaths = field::Empty)
    )]
    pub fn step(&mut self, shock: u32) -> Result<Flows, Error> {
        if shock > self.config.capacity {
            return Err(Error::Step("shock exceeds the peak capacity"));
        }
        let next = self.tick.checked_add(1).ok_or(Error::Step("the tick counter is exhausted"))?;
        let mut flows = Flows::default();
        self.renew(shock, &mut flows);
        self.propose();
        self.settle(next, &mut flows);
        self.audit(&flows);
        self.tick = next;
        Span::current().record("deaths", flows.deaths);
        if flows.deaths > 0 && self.agents.is_empty() {
            info!(tick = self.tick, "population extinct");
        }
        Ok(flows)
    }

    #[instrument(level = "trace", skip_all)]
    fn renew(&mut self, shock: u32, flows: &mut Flows) {
        for (sugar, &capacity) in self.sugar.iter_mut().zip(&self.capacities) {
            let destroyed = shock.min(*sugar);
            let kept = *sugar - destroyed;
            let regrown = self.config.regrowth.min(capacity - kept);
            *sugar = kept + regrown;
            flows.destroyed += u64::from(destroyed);
            flows.regenerated += u64::from(regrown);
        }
    }

    /// Everyone chooses from the same image of the world; the best claim on a cell stands.
    #[instrument(level = "trace", skip_all)]
    fn propose(&mut self) {
        self.proposals.clear();
        for (slot, agent) in (0_u32..).zip(&self.agents) {
            let target = self.best_site(agent);
            self.proposals.push(target);
            if target == agent.position {
                continue;
            }
            let claim = self.sites[target as usize];
            assert_ne!(claim, OCCUPIED, "an agent chose an occupied cell");
            // Slots follow identities, so a later claimant also wins an equal priority.
            if claim == VACANT
                || self.priority(agent.id) >= self.priority(self.agents[claim as usize].id)
            {
                self.sites[target as usize] = slot;
            }
        }
    }

    /// Most sugar, then nearest, then lowest index, among home and visible free cells.
    fn best_site(&self, agent: &Agent) -> u32 {
        let (width, height) = (self.config.width, self.config.height);
        let home = agent.position;
        let (x, y) = (home % width, home / width);
        let mut best = (self.sugar[home as usize], Reverse(0), Reverse(home));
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
                    let sugar = self.sugar[site as usize];
                    best = best.max((sugar, Reverse(distance), Reverse(site)));
                }
            }
        }
        best.2.0
    }

    /// Move the winners, then harvest, metabolize, and bury.
    #[instrument(level = "trace", skip_all)]
    fn settle(&mut self, next: u32, flows: &mut Flows) {
        let Self { config, sugar, agents, sites, proposals, .. } = self;
        assert_eq!(agents.len(), proposals.len());
        let mut claims = (0_u32..).zip(proposals.iter());
        agents.retain_mut(|agent| {
            let (slot, &target) = claims.next().expect("one proposal per agent");
            if sites[target as usize] == slot {
                sites[agent.position as usize] = VACANT;
                sites[target as usize] = OCCUPIED;
                agent.position = target;
            }
            let harvest = u64::from(std::mem::take(&mut sugar[agent.position as usize]));
            let held = agent.wealth.checked_add(harvest).expect("bounded by the config limits");
            let eaten = held.min(agent.metabolism.into());
            agent.wealth = held - eaten;
            flows.harvested += harvest;
            flows.consumed += eaten;
            let survives = agent.wealth > 0 && next < config.lifespan;
            if !survives {
                sites[agent.position as usize] = VACANT;
                flows.expired += agent.wealth;
                flows.deaths += 1;
            }
            survives
        });
    }

    /// Recount all sugar and reconcile it with the flows.
    #[instrument(level = "trace", skip_all)]
    fn audit(&mut self, flows: &Flows) {
        let closing = self.count();
        let sources = self.stock + flows.regenerated;
        let sinks = flows.destroyed + flows.consumed + flows.expired;
        assert_eq!(sources, closing + sinks, "sugar does not reconcile: {flows:?}");
        self.stock = closing;
    }

    fn count(&self) -> u64 {
        let land: u64 = self.sugar.iter().map(|&sugar| u64::from(sugar)).sum();
        land + self.agents.iter().map(|agent| agent.wealth).sum::<u64>()
    }
}
