use std::collections::BTreeMap;

use sugarscape_engine::{Action, Alone, Config, Government, Intervention, Simulation, Workers};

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

            if random.below(4) == 0 {
                Self::intervene(&config, &mut [&mut simulation, &mut resumed], &mut oracle, random);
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

    /// Change a setting or a stock everywhere. A lawful change must pass, leave a state that a
    /// snapshot restores, and agree with the oracle; any other must leave no trace.
    fn intervene(
        founded: &Config,
        worlds: &mut [&mut Simulation],
        oracle: &mut Oracle,
        random: &mut Random,
    ) {
        let intervention = Self::draw_intervention(founded, &oracle.config, random);
        let lawful = Self::is_lawful(founded, &oracle.config, &intervention);
        let mut expected = None;
        for world in worlds {
            let before = world.snapshot();
            if let Ok(flows) = world.intervene(&intervention) {
                assert!(lawful, "an unlawful change passed: {intervention:?}");
                let snapshot = world.snapshot();
                let restored = Simulation::restore(&snapshot).expect("a reachable state");
                assert_eq!(restored.snapshot(), snapshot, "{intervention:?} left another state");
                assert!(expected.is_none_or(|expected| expected == flows), "worlds differ");
                expected = Some(flows);
            } else {
                assert!(!lawful, "a lawful change was refused: {intervention:?}");
                assert_eq!(world.snapshot(), before, "a refused change left a trace");
            }
        }
        if let Some(flows) = expected {
            assert_eq!(flows, oracle.intervene(&intervention), "flows of {intervention:?}");
        }
    }

    /// Mostly changes the world can take, at their limits and beyond them.
    fn draw_intervention(founded: &Config, now: &Config, random: &mut Random) -> Intervention {
        let whole = Government::WHOLE;
        let kind = random.below(9);
        if kind == 0 {
            return Intervention::Policy(match &founded.government {
                Some(constitution) if random.below(4) > 0 => Case::reform(constitution, random),
                _ => Case::government(random),
            });
        }
        // Output beyond all that the land ever grew needs strong firms and then a fall.
        let collapse = random.below(2) == 0;
        let mut value = |low: u32, high: u32| match random.below(8) {
            0 => low.saturating_sub(1),
            1 => high + 1,
            2 => high,
            _ => random.within(low, high),
        };
        match kind {
            1 => Intervention::Inheritance(random.below(2) == 0),
            2 => Intervention::Regrowth(value(1, now.capacity)),
            3 => Intervention::Trade(value(0, 200)),
            4 if collapse => Intervention::Productivity(1),
            4 => Intervention::Productivity(value(1, 100_000)),
            5 => Intervention::Automation(value(0, whole)),
            6 => Intervention::Lending {
                leverage: value(1, Config::LEVERAGE_MAX),
                interest: value(0, whole),
                collateral: value(0, whole),
            },
            8 => Intervention::Entry(value(1, 6)),
            _ => Intervention::Destruction(value(0, whole)),
        }
    }

    /// The limits of `Config` and ADR 8, restated.
    fn is_lawful(founded: &Config, now: &Config, intervention: &Intervention) -> bool {
        let whole = Government::WHOLE;
        let (industry, credit) = (now.industry.is_some(), now.credit.is_some());
        match *intervention {
            Intervention::Policy(ref policy) => now.government.as_ref().is_some_and(|old| {
                let bound =
                    (policy.period, policy.mint, policy.vote) == (old.period, old.mint, old.vote);
                let flat = policy.vote.is_none() || matches!(policy.income_tax[..], [] | [[0, _]]);
                let rates = [policy.sales_tax, policy.wealth_tax, policy.estate_tax];
                let brackets = policy.income_tax.iter().map(|bracket| bracket[1]);
                bound
                    && flat
                    && rates.into_iter().chain(brackets).all(|rate| rate <= whole)
                    && policy.income_tax.is_sorted_by(|a, b| a[0] < b[0])
                    && policy.transfer <= Config::CASH_MAX
                    && policy.below != Some(0)
                    && founded.government.is_some()
            }),
            Intervention::Inheritance(inheritance) => !inheritance || now.fertility.is_some(),
            Intervention::Regrowth(regrowth) => (1..=now.capacity).contains(&regrowth),
            Intervention::Trade(trade) => {
                trade == 0 || trade <= Config::TRADE_MAX && now.spice.is_some()
            }
            Intervention::Productivity(productivity) => {
                industry && (1..=Config::PRODUCTIVITY_MAX).contains(&productivity)
            }
            Intervention::Automation(automation) => industry && automation <= whole,
            Intervention::Entry(entrants) => {
                industry && (1..=Config::FIRMS_MAX).contains(&entrants)
            }
            Intervention::Lending { leverage, interest, collateral } => {
                credit
                    && (1..=Config::LEVERAGE_MAX).contains(&leverage)
                    && interest <= whole
                    && collateral <= whole
            }
            Intervention::Destruction(share) => industry && share <= whole,
        }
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
