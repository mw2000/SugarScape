use std::collections::{BTreeMap, BTreeSet};

use sugarscape_engine::{Agent, Config, Flows, Simulation};

/// The rules of `ARCHITECTURE.md`, written for obviousness: coordinates, maps, and full scans.
#[derive(Debug)]
pub struct Oracle {
    config: Config,
    tick: u32,
    land: Vec<u32>,
    capacities: Vec<u32>,
    agents: BTreeMap<u32, Agent>,
}

impl Oracle {
    /// Check a new world, then follow it.
    #[must_use]
    pub fn found(simulation: &Simulation) -> Self {
        let config = simulation.config().clone();
        let agents: BTreeMap<_, _> = simulation.agents().iter().map(|&a| (a.id, a)).collect();
        assert_eq!(agents.len(), config.agents as usize, "founders have distinct identities");
        for agent in agents.values() {
            assert_eq!(agent.wealth, u64::from(config.wealth));
            assert!((config.vision[0]..=config.vision[1]).contains(&agent.vision));
            assert!((config.metabolism[0]..=config.metabolism[1]).contains(&agent.metabolism));
        }
        let capacities = simulation.capacities().to_vec();
        assert_eq!(capacities.iter().max(), Some(&config.capacity), "a peak has full capacity");
        assert_eq!(simulation.sugar(), capacities, "land starts full");
        let oracle = Self { config, tick: 0, land: capacities.clone(), capacities, agents };
        oracle.compare(simulation);
        oracle
    }

    /// Advance one tick, resolving conflicts by the engine's published priorities.
    pub fn step(&mut self, shock: u32, priorities: &[u64]) -> Flows {
        let mut flows = Flows::default();
        for (sugar, &capacity) in self.land.iter_mut().zip(&self.capacities) {
            let shocked = sugar.saturating_sub(shock);
            let regrown = (shocked + self.config.regrowth).min(capacity);
            flows.destroyed += u64::from(*sugar - shocked);
            flows.regenerated += u64::from(regrown - shocked);
            *sugar = regrown;
        }

        let occupied: BTreeSet<u32> = self.agents.values().map(|agent| agent.position).collect();
        let mut contests: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for agent in self.agents.values() {
            let target = self.choose(agent, &occupied);
            if target != agent.position {
                contests.entry(target).or_default().push(agent.id);
            }
        }
        for (target, claimants) in contests {
            let winner = claimants.into_iter().max_by_key(|&id| (priorities[id as usize], id));
            let winner = winner.expect("a contest has claimants");
            self.agents.get_mut(&winner).expect("claimants are alive").position = target;
        }

        self.tick += 1;
        let old = self.tick >= self.config.lifespan;
        for (id, mut agent) in std::mem::take(&mut self.agents) {
            let harvest = u64::from(std::mem::take(&mut self.land[agent.position as usize]));
            let need = u64::from(agent.metabolism);
            flows.harvested += harvest;
            flows.consumed += need.min(agent.wealth + harvest);
            agent.wealth = (agent.wealth + harvest).saturating_sub(need);
            if old || agent.wealth == 0 {
                flows.expired += agent.wealth;
                flows.deaths += 1;
            } else {
                self.agents.insert(id, agent);
            }
        }
        flows
    }

    /// Require the engine to be in the same state.
    pub fn compare(&self, simulation: &Simulation) {
        assert_eq!(simulation.tick(), self.tick);
        assert_eq!(simulation.sugar(), self.land, "land after tick {}", self.tick);
        let agents: Vec<_> = self.agents.values().copied().collect();
        assert_eq!(simulation.agents(), agents, "agents after tick {}", self.tick);
        let cells: BTreeSet<_> = agents.iter().map(|agent| agent.position).collect();
        assert_eq!(cells.len(), agents.len(), "two agents share a cell");
    }

    /// Scan the whole map for cells in sight and rank them.
    fn choose(&self, agent: &Agent, occupied: &BTreeSet<u32>) -> u32 {
        let width = self.config.width;
        let (x, y) = (agent.position % width, agent.position / width);
        let mut ranked: Vec<_> = (0..self.config.height)
            .flat_map(|row| (0..width).map(move |column| (column, row)))
            .filter_map(|(column, row)| {
                let site = row * width + column;
                let distance = if row == y {
                    self.gap(x, column, width)
                } else if column == x {
                    self.gap(y, row, self.config.height)
                } else {
                    return None;
                };
                let free = site == agent.position || !occupied.contains(&site);
                let seen = distance <= agent.vision && free;
                seen.then(|| (u32::MAX - self.land[site as usize], distance, site))
            })
            .collect();
        ranked.sort_unstable();
        ranked[0].2
    }

    /// Shortest way between two coordinates of an axis.
    fn gap(&self, from: u32, to: u32, length: u32) -> u32 {
        let direct = from.abs_diff(to);
        if self.config.torus { direct.min(length - direct) } else { direct }
    }
}
