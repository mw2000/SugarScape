use std::collections::BTreeMap;

use sugarscape_engine::{Action, Alone, Config, Franchise, Government, Simulation, Vote, Workers};

use sugarscape_metrics::Metrics;

use crate::{Case, Census, Oracle, Random};

/// Workers that never help, but take the parts in the least convenient order.
struct Shards(usize);

impl Workers for Shards {
    fn parts(&self, _: usize) -> usize {
        self.0
    }

    fn run(&self, parts: usize, work: &(dyn Fn(usize) + Sync)) {
        (0..parts).rev().for_each(work);
    }
}

/// One full life of a world.
#[derive(Debug)]
pub struct Scenario;

impl Scenario {
    /// Run past extinction, checking every tick.
    pub fn run(case: &mut Case, random: &mut Random) {
        let config = case.config.clone();
        let mut simulation = Simulation::new(config.clone()).expect("drawn within the limits");
        let mut oracle = Oracle::found(&simulation);
        let mut resumed = simulation.clone();
        // Long enough to bury every founder, and for several generations where there are any.
        let ticks = config.lifespan[1] * if config.fertility.is_some() { 3 } else { 1 };
        let resume_at = random.within(0, ticks);

        // Rule-followers alone, a mixture, or a world where everybody decides everything.
        let autonomy = [0, 2, 4][random.below(3) as usize];
        for tick in 0..=ticks {
            if tick == resume_at {
                let snapshot = simulation.snapshot();
                resumed = Simulation::restore(&snapshot).expect("a snapshot restores");
                assert_eq!(resumed.snapshot(), snapshot, "restoring changed the state");
            }
            let shock = match random.below(8) {
                0 => config.capacity,
                1 => random.within(0, config.capacity),
                _ => 0,
            };
            case.shocks.push(shock);

            if config.government.is_some() && random.below(4) == 0 {
                Self::reform(&config, &mut [&mut simulation, &mut resumed], &mut oracle, random);
            }
            let actions = Self::decide(&simulation, &oracle, autonomy, random);
            if !actions.is_empty() && random.below(8) == 0 {
                Self::trespass(&mut simulation, &oracle, &actions, random);
            }

            let expected = oracle.step(shock, &actions, &simulation);
            let flows = simulation.act(shock, &actions, &Alone).expect("legal actions");
            assert_eq!(flows, expected, "flows at tick {tick}");
            oracle.compare(&simulation);
            Census::check(&simulation, &flows, &Metrics::observe(&simulation, &flows));
            // The second engine also cuts its work into parts, and finishes the last part first.
            let shards = Shards(random.within(1, 7) as usize);
            let resumed_flows = resumed.act(shock, &actions, &shards);
            assert_eq!(resumed_flows, Ok(flows), "resumed flows at tick {tick}");
            assert_eq!(resumed.fingerprint(), simulation.fingerprint(), "resumed state at {tick}");
        }

        if config.fertility.is_none() {
            assert!(simulation.agents().is_empty(), "someone outlived the lifespan");
        }
        let before = simulation.snapshot();
        assert!(simulation.step(config.capacity + 1).is_err(), "an impossible shock passed");
        assert_eq!(simulation.snapshot(), before, "a refused step changed the state");
    }

    /// Draw legal actions. Of every four choices, `autonomy` are the agent's own.
    fn decide(
        simulation: &Simulation,
        oracle: &Oracle,
        autonomy: u32,
        random: &mut Random,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if autonomy == 0 {
            return actions;
        }
        for agent in simulation.agents() {
            let seen = oracle.paths(agent);
            assert!(
                simulation.view(agent).eq(Self::by_ray(&seen)),
                "agent {} sees something else",
                agent.id
            );
            let open: Vec<u32> = seen
                .into_iter()
                .filter(|&(_, (_, is_free))| is_free)
                .map(|(path, _)| path)
                .collect();
            let choice = random.below(u32::try_from(open.len()).expect("few paths")) as usize;
            let path = open[choice];
            let own_path = random.below(4) < autonomy;
            let trades = simulation.config().market.is_some();
            let own_thrift = trades && random.below(4) < autonomy;
            let own_markup = trades && random.below(4) < autonomy;
            actions.push(Action {
                path: own_path.then_some(path),
                thrift: own_thrift.then(|| random.within(1, 40)),
                markup: own_markup.then(|| match random.below(8) {
                    0 => Action::MARKUP_MAX,
                    _ => random.within(0, 20_000),
                }),
            });
        }
        actions
    }

    /// Home, then the paths of each direction from near to far.
    fn by_ray(paths: &BTreeMap<u32, (u32, bool)>) -> impl Iterator<Item = (u32, u32, bool)> {
        let mut paths: Vec<_> =
            paths.iter().map(|(&path, &(cell, is_free))| (path, cell, is_free)).collect();
        paths.sort_by_key(|&(path, ..)| (path > 0, path.saturating_sub(1) % 4, path));
        paths.into_iter()
    }

    /// Change the policy everywhere, and check that the bounds on it hold.
    fn reform(
        founded: &Config,
        worlds: &mut [&mut Simulation],
        oracle: &mut Oracle,
        random: &mut Random,
    ) {
        let constitution = founded.government.as_ref().expect("a government");
        let policy = Case::reform(constitution, random);
        let vote = match policy.vote {
            Some(_) => None,
            None => Some(Vote { step: 1, by: Franchise::Cash }),
        };
        for world in worlds {
            let before = world.snapshot();
            for broken in [
                Government { mint: policy.mint + 1, ..policy.clone() },
                Government { period: policy.period + 1, ..policy.clone() },
                Government { sales_tax: Government::WHOLE + 1, ..policy.clone() },
                Government { vote, income_tax: Vec::new(), ..policy.clone() },
            ] {
                assert!(world.enact(broken).is_err(), "an unlawful policy passed");
            }
            assert_eq!(world.snapshot(), before, "a refused policy changed the state");
            world.enact(policy.clone()).expect("a lawful policy");
        }
        oracle.enact(policy);
    }

    /// One illegal action must stop the whole tick.
    fn trespass(
        simulation: &mut Simulation,
        oracle: &Oracle,
        actions: &[Action],
        random: &mut Random,
    ) {
        let before = simulation.snapshot();
        let mut actions = actions.to_vec();
        let slot = random.below(u32::try_from(actions.len()).expect("few agents")) as usize;
        let agent = simulation.agents()[slot];
        let path = random.below(4 * agent.vision + 5);
        if random.below(4) == 0 {
            actions.pop();
            if actions.is_empty() {
                return;
            }
        } else if !oracle.paths(&agent).get(&path).is_some_and(|&(_, is_free)| is_free) {
            actions[slot].path = Some(path);
        } else {
            let trades = simulation.config().market.is_some();
            if random.below(2) == 0 {
                actions[slot].thrift = Some(u32::from(!trades));
            } else {
                actions[slot].markup = Some(if trades { Action::MARKUP_MAX + 1 } else { 0 });
            }
        }
        assert!(simulation.act(0, &actions, &Alone).is_err(), "an impossible action passed");
        assert_eq!(simulation.snapshot(), before, "a refused action changed the state");
    }
}
