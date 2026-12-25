use std::num::NonZeroUsize;

use sugarscape_engine::{Action, Agent, Config, Error, Government, Simulation};
use tracing::{Span, instrument};

use crate::world::World;
use crate::{Layout, Reward, Social};

/// What a tick brought the agents that acted in it, one entry per row before the tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Rewards.
    pub rewards: Vec<f32>,
    /// Whether the agent is still alive.
    pub alive: Vec<bool>,
}

/// Many worlds with the same rules, played together.
#[derive(Clone, Debug)]
pub struct Batch {
    config: Config,
    worlds: Vec<World>,
    layout: Layout,
    reward: Reward,
    /// The only identity that acts and observes, if not everyone.
    focus: Option<u32>,
    workers: NonZeroUsize,
}

impl Batch {
    /// Found one world per seed.
    ///
    /// # Errors
    ///
    /// Refuses a configuration outside the limits.
    pub fn new(
        config: Config,
        seeds: &[u64],
        layout: Layout,
        reward: Reward,
        focus: Option<u32>,
        workers: NonZeroUsize,
    ) -> Result<Self, Error> {
        let found = |&seed: &u64| World::new(Config { seed, ..config.clone() });
        let worlds = seeds.iter().map(found).collect::<Result<_, _>>()?;
        Ok(Self { config, worlds, layout, reward, focus, workers })
    }

    /// Columns and paths of this batch.
    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Number of worlds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.worlds.len()
    }

    /// Whether there are no worlds.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.worlds.is_empty()
    }

    /// One world's simulation.
    #[must_use]
    pub fn simulation(&self, world: usize) -> &Simulation {
        &self.worlds[world].simulation
    }

    /// Found a world again from another seed, with the original policy.
    ///
    /// # Errors
    ///
    /// None in practice: the configuration was accepted before.
    pub fn reset(&mut self, world: usize, seed: u64) -> Result<(), Error> {
        self.worlds[world] = World::new(Config { seed, ..self.config.clone() })?;
        Ok(())
    }

    /// Continue a world from another state. Prices and the last transfer are not part of a state,
    /// so observations show them as zero until they occur again.
    ///
    /// # Errors
    ///
    /// Refuses a world that differs in more than its seed and its government's policy.
    pub fn load(&mut self, world: usize, simulation: Simulation) -> Result<(), Error> {
        let loaded = simulation.config();
        let government = match (&self.config.government, &loaded.government) {
            (Some(ours), Some(theirs))
                if (ours.period, ours.mint) == (theirs.period, theirs.mint) =>
            {
                Some(theirs.clone())
            }
            _ => self.config.government.clone(),
        };
        if *loaded != (Config { seed: loaded.seed, government, ..self.config.clone() }) {
            return Err(Error::Snapshot("the state belongs to another kind of world"));
        }
        self.worlds[world] = simulation.into();
        Ok(())
    }

    /// Change a government's policy from the coming tick on.
    ///
    /// # Errors
    ///
    /// Refuses what `Simulation::enact` refuses.
    pub fn enact(&mut self, world: usize, policy: Government) -> Result<(), Error> {
        self.worlds[world].simulation.enact(policy)
    }

    /// Rows of each world: row `offsets[w]` is the first of world `w`, and the last entry is the
    /// number of rows.
    #[must_use]
    pub fn offsets(&self) -> Vec<usize> {
        let ends = self.worlds.iter().scan(0, |rows, world| {
            *rows += Self::actors(self.focus, world).len();
            Some(*rows)
        });
        std::iter::once(0).chain(ends).collect()
    }

    /// Identity of the agent in each row.
    #[must_use]
    pub fn identities(&self) -> Vec<u32> {
        let actors = self.worlds.iter().flat_map(|world| Self::actors(self.focus, world));
        actors.map(|agent| agent.id).collect()
    }

    fn actors(focus: Option<u32>, world: &World) -> &[Agent] {
        let agents = world.simulation.agents();
        let Some(focus) = focus else { return agents };
        agents
            .binary_search_by_key(&focus, |agent| agent.id)
            .map_or(&[], |slot| &agents[slot..=slot])
    }

    /// Observations and masks, row by row.
    #[must_use]
    #[instrument(level = "debug", skip_all, fields(worlds = self.worlds.len()))]
    pub fn observe(&mut self) -> (Vec<f32>, Vec<bool>) {
        let (layout, focus) = (self.layout, self.focus);
        let parts = self.each(|_, world| {
            let actors = Self::actors(focus, world);
            let mut columns = Vec::with_capacity(actors.len() * layout.width());
            let mut mask = Vec::with_capacity(actors.len() * layout.paths());
            for agent in actors {
                layout.observe(world, agent, &mut columns, &mut mask);
            }
            (columns, mask)
        });
        let (columns, masks): (Vec<_>, Vec<_>) = parts.into_iter().unzip();
        (columns.concat(), masks.concat())
    }

    /// Advance every world one tick with one action per row. A closed path means staying home.
    ///
    /// # Errors
    ///
    /// Refuses a wrong number of actions and a thrift that is out of range, before any world
    /// moves. Fails after some have moved only if a world can never step again.
    #[instrument(level = "debug", skip_all, fields(worlds = self.worlds.len(), rows = actions.len()))]
    pub fn step(&mut self, actions: &[Action]) -> Result<Outcome, Error> {
        let offsets = self.offsets();
        if offsets.last() != Some(&actions.len()) {
            return Err(Error::Step("give one action per row"));
        }
        for thrift in actions.iter().filter_map(|action| action.thrift) {
            if self.config.market.is_none() || !(1..=Config::CAPACITY_MAX).contains(&thrift) {
                return Err(Error::Step("thrift needs a market and must be within its limits"));
            }
        }
        let (layout, reward, focus) = (self.layout, self.reward, self.focus);
        let parts = self.each(|index, world| {
            let actions = &actions[offsets[index]..offsets[index + 1]];
            let before = Self::actors(focus, world).to_vec();
            let mut lawful = Vec::with_capacity(actions.len());
            for (agent, action) in before.iter().zip(actions) {
                let is_open = |path: u32| {
                    (path as usize) < layout.paths()
                        && world.simulation.view(agent).any(|(p, _, is_free)| p == path && is_free)
                };
                let path = action.path.map(|path| if is_open(path) { path } else { Action::HOME });
                lawful.push(Action { path, ..*action });
            }
            if let (Some(focus), Some(&action)) = (focus, lawful.first()) {
                let everyone = world.simulation.agents().iter();
                let act =
                    |agent: &Agent| if agent.id == focus { action } else { Action::default() };
                lawful = everyone.map(act).collect();
            }
            world.act(&lawful)?;

            let agents = world.simulation.agents();
            let mut outcome = Outcome::default();
            for before in &before {
                let after = agents.binary_search_by_key(&before.id, |agent| agent.id);
                let after = after.ok().map(|slot| &agents[slot]);
                outcome.rewards.push(reward.of(before, after));
                outcome.alive.push(after.is_some());
            }
            Ok(outcome)
        });
        let mut all = Outcome::default();
        for part in parts {
            let part = part?;
            all.rewards.extend(part.rewards);
            all.alive.extend(part.alive);
        }
        Ok(all)
    }

    /// Run every world for some ticks under the built-in rule.
    ///
    /// # Errors
    ///
    /// Fails if a world reaches its last tick.
    #[instrument(level = "debug", skip(self), fields(worlds = self.worlds.len()))]
    pub fn advance(&mut self, ticks: u32) -> Result<(), Error> {
        self.each(|_, world| world.advance(ticks)).into_iter().collect()
    }

    /// `Social::INDICATORS` of every world.
    #[must_use]
    pub fn indicators(&mut self) -> Vec<[f64; Social::INDICATORS.len()]> {
        self.each(|_, world| Social::indicators(world))
    }

    /// `Social::OBJECTIVES` of every world.
    #[must_use]
    pub fn objectives(&mut self) -> Vec<[f64; Social::OBJECTIVES.len()]> {
        self.each(|_, world| Social::objectives(world))
    }

    /// Visit every world, on several threads if the batch has them. Results are in world order.
    fn each<T: Send>(&mut self, visit: impl Fn(usize, &mut World) -> T + Sync) -> Vec<T> {
        let size = self.worlds.len().div_ceil(self.workers.get()).max(1);
        if size >= self.worlds.len() {
            return self.worlds.iter_mut().enumerate().map(|(i, world)| visit(i, world)).collect();
        }
        let (visit, span) = (&visit, Span::current());
        std::thread::scope(|scope| {
            let threads: Vec<_> = (0..)
                .step_by(size)
                .zip(self.worlds.chunks_mut(size))
                .map(|(first, worlds)| {
                    let span = span.clone();
                    scope.spawn(move || {
                        let _entered = span.entered();
                        (first..).zip(worlds).map(|(i, world)| visit(i, world)).collect::<Vec<_>>()
                    })
                })
                .collect();
            let join = |thread: std::thread::ScopedJoinHandle<'_, Vec<T>>| {
                thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            };
            threads.into_iter().flat_map(join).collect()
        })
    }
}
