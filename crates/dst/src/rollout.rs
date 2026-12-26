use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use sugarscape_engine::{Action, Agent, Alone, Config, Intervention, Simulation};
use sugarscape_learning::{Batch, Layout, Reward, Social};

use crate::{Case, Random};

/// Many worlds played through a `Batch`, against the same worlds stepped one by one.
#[derive(Debug)]
pub struct Rollout;

impl Rollout {
    const REWARDS: [Reward; 3] = [Reward::Survival, Reward::Utility, Reward::Wealth];

    /// Play a few worlds with random actions, legal or not, and rebuild every row by hand.
    pub fn run(case: &mut Case, random: &mut Random) {
        let config = case.config.clone();
        let layout = Layout {
            reach: random.within(1, config.vision[1] + 2),
            own: random.below(4) > 0,
            sight: random.below(4) > 0,
            public: random.below(4) > 0,
        };
        let reward = Self::REWARDS[random.below(3) as usize];
        let focus = (random.below(3) == 0).then(|| random.below(config.agents + 2));
        let seeds: Vec<u64> =
            (0..random.within(1, 5)).map(|i| config.seed + u64::from(i)).collect();
        let workers = |count| NonZeroUsize::new(count).expect("positive");
        let threads = workers(random.within(1, 4) as usize);
        let found = |workers| Batch::new(config.clone(), &seeds, layout, reward, focus, workers);
        let mut batch = found(threads).expect("drawn within the limits");
        let mut serial = found(workers(1)).expect("drawn within the limits");
        let world = |&seed: &u64| Simulation::new(Config { seed, ..config.clone() });
        let mut twins: Vec<_> = seeds.iter().map(|seed| world(seed).expect("valid")).collect();

        for _ in 0..random.within(1, 12) {
            let observed = batch.observe();
            assert_eq!(observed, serial.observe(), "threads changed an observation");
            let (columns, mask) = observed;
            let rows: Vec<_> = (0..)
                .zip(&twins)
                .flat_map(|(world, twin)| twin.agents().iter().map(move |agent| (world, *agent)))
                .filter(|(_, agent)| focus.is_none_or(|focus| agent.id == focus))
                .collect();
            let identities: Vec<_> = rows.iter().map(|(_, agent)| agent.id).collect();
            assert_eq!(batch.identities(), identities, "rows out of order");
            assert_eq!(columns.len(), rows.len() * layout.width());
            assert_eq!(mask.len(), rows.len() * layout.paths());

            let mut actions = Vec::new();
            let mut lawful: Vec<BTreeMap<u32, Action>> = vec![BTreeMap::new(); twins.len()];
            for (row, (world, agent)) in rows.iter().enumerate() {
                let open = &mask[row * layout.paths()..][..layout.paths()];
                let twin = &twins[*world];
                let paths: BTreeMap<_, _> =
                    twin.view(agent).map(|(path, cell, is_free)| (path, (cell, is_free))).collect();
                for (path, &is_open) in (0..).zip(open) {
                    let truly = paths.get(&path).is_some_and(|&(_, is_free)| is_free);
                    assert_eq!(is_open, truly, "agent {} path {path}", agent.id);
                }
                if layout.sight {
                    let start = row * layout.width() + if layout.own { 9 } else { 0 };
                    Self::check_sight(twin, &paths, &columns[start..][..3 * layout.paths()]);
                }
                let path = random.below(4 * layout.reach + 6);
                let thrift = config.market.map(|_| random.within(1, 40));
                let markup = config.market.map(|_| random.within(0, 20_000));
                let is_open = open.get(path as usize) == Some(&true);
                let decides = random.below(4) > 0;
                actions.push(Action { path: decides.then_some(path), thrift, markup });
                let path = decides.then_some(if is_open { path } else { Action::HOME });
                lawful[*world].insert(agent.id, Action { path, thrift, markup });
            }
            if let Some(action) = actions.first().copied() {
                let before = batch.simulation(0).fingerprint();
                assert!(batch.step(&actions[1..]).is_err(), "an action was missing");
                let broken = Action { thrift: Some(0), ..action };
                actions[0] = broken;
                assert!(batch.step(&actions).is_err(), "a thrift of zero passed");
                actions[0] = action;
                assert_eq!(batch.simulation(0).fingerprint(), before, "a refusal moved a world");
            }

            let outcome = batch.step(&actions).expect("legal");
            assert_eq!(serial.step(&actions).expect("legal"), outcome, "threads changed a tick");
            for (twin, lawful) in twins.iter_mut().zip(&lawful) {
                let everyone = twin.agents().iter();
                let actions: Vec<_> = everyone
                    .map(|agent| lawful.get(&agent.id).copied().unwrap_or_default())
                    .collect();
                twin.act(0, &actions, &Alone).expect("legal");
            }
            for (row, (world, before)) in rows.iter().enumerate() {
                let after = twins[*world].agents().iter().find(|agent| agent.id == before.id);
                assert_eq!(outcome.alive[row], after.is_some());
                let expected = match (reward, after) {
                    (Reward::Survival, after) => f64::from(u8::from(after.is_some())),
                    (Reward::Utility, None) => 0.0,
                    (Reward::Utility, Some(agent)) => {
                        let held = agent.wealth.map(Self::number);
                        let [a, b] = agent.metabolism.map(f64::from);
                        let product = held[0].powf(a) * held[1].max(1.0).powf(b);
                        product.ln() / (a + b)
                    }
                    (Reward::Wealth, after) => {
                        let sum = |wealth: [u64; 2]| Self::number(wealth[0] + wealth[1]);
                        after.map_or(0.0, |agent| sum(agent.wealth)) - sum(before.wealth)
                    }
                };
                let error = (f64::from(outcome.rewards[row]) - expected).abs();
                assert!(error < 1e-3, "reward {} not {expected}", outcome.rewards[row]);
            }
            for (index, twin) in twins.iter().enumerate() {
                assert_eq!(batch.simulation(index).fingerprint(), twin.fingerprint(), "{index}");
            }
        }
        Self::govern(&mut batch, &mut twins, &config, random);
    }

    /// Swap worlds, change policies, let time pass, and score the result by hand.
    fn govern(batch: &mut Batch, twins: &mut [Simulation], config: &Config, random: &mut Random) {
        let last = twins.len() - 1;
        let moved = Simulation::restore(&twins[last].snapshot()).expect("a snapshot restores");
        batch.load(0, moved.clone()).expect("a world of the same kind");
        twins[0] = moved;
        let stranger = Config { regrowth: 1, capacity: config.capacity + 1, ..config.clone() };
        let stranger = Simulation::new(stranger).expect("a larger capacity is valid");
        assert!(batch.load(0, stranger).is_err(), "a world of another kind passed");
        if let Some(constitution) = &config.government {
            let policy = Case::reform(constitution, random);
            batch.enact(last, policy.clone()).expect("a lawful policy");
            twins[last].intervene(&Intervention::Policy(policy)).expect("a lawful policy");
        }
        let ticks = random.within(1, 10);
        batch.advance(ticks).expect("few ticks");
        let scores = batch.objectives();
        for (index, (twin, scores)) in twins.iter_mut().zip(scores).enumerate() {
            let mut harvest = 0;
            for _ in 0..ticks {
                let flows = twin.step(0).expect("few ticks");
                harvest += flows.harvested.iter().chain(&flows.produced).sum::<u64>();
            }
            assert_eq!(batch.simulation(index).fingerprint(), twin.fingerprint(), "{index}");
            let founders = f64::from(config.agents);
            let welfare = |agent: &Agent| {
                let [a, b] = agent.metabolism.map(f64::from);
                let [sugar, spice] = agent.wealth.map(Self::number);
                (sugar.powf(a) * spice.max(1.0).powf(b)).powf(1.0 / (a + b))
            };
            let all: Vec<f64> = twin.agents().iter().map(welfare).collect();
            let goods: Vec<f64> =
                twin.agents().iter().map(|a| Self::number(a.wealth[0] + a.wealth[1])).collect();
            let gaps: f64 =
                goods.iter().flat_map(|a| goods.iter().map(move |b| (a - b).abs())).sum();
            let people = Self::number(goods.len() as u64);
            let gini = gaps / (2.0 * people * goods.iter().sum::<f64>()).max(1.0);
            let mut sorted = goods.clone();
            sorted.sort_by(f64::total_cmp);
            let middle = sorted.len() / 2;
            let poor = goods.iter().filter(|&&held| {
                let twice_median = sorted[middle] + sorted[(sorted.len() - 1) / 2];
                4.0 * held < twice_median
            });
            let poverty =
                if all.is_empty() { 1.0 } else { Self::number(poor.count() as u64) / people };
            let minimum = all.iter().copied().reduce(f64::min).unwrap_or(0.0);
            let expected = [
                all.iter().sum::<f64>() / founders,
                all.iter().map(|w| (1.0 + w).ln()).sum::<f64>() / founders,
                minimum,
                all.iter().sum::<f64>() / founders * (1.0 - gini),
                Self::number(harvest) / founders / f64::from(ticks),
                -poverty,
                people / founders,
            ];
            for ((name, score), expected) in Social::OBJECTIVES.iter().zip(scores).zip(expected) {
                let error = (score - expected).abs();
                assert!(error < 1e-5 * expected.abs().max(1.0), "{name}: {score}, not {expected}");
            }
        }

        batch.reset(last, config.seed).expect("a valid world");
        let founded = Simulation::new(config.clone()).expect("a valid world");
        let again = batch.simulation(last);
        assert_eq!(again.fingerprint(), founded.fingerprint(), "a reset left something behind");
    }

    fn check_sight(twin: &Simulation, paths: &BTreeMap<u32, (u32, bool)>, columns: &[f32]) {
        for (path, shown) in (0..).zip(columns.chunks(3)) {
            let expected = paths.get(&path).map_or([0.0; 3], |&(cell, is_free)| {
                let on = |good: usize| {
                    let units = twin.land()[good].get(cell as usize).copied().unwrap_or(0);
                    f64::from(units) / f64::from(twin.config().capacity)
                };
                [on(0), on(1), if is_free { 1.0 } else { -1.0 }]
            });
            for (&shown, expected) in shown.iter().zip(expected) {
                assert!((f64::from(shown) - expected).abs() < 1e-6, "path {path} is misdrawn");
            }
        }
    }

    fn number(units: u64) -> f64 {
        f64::from(u32::try_from(units).expect("small worlds"))
    }
}
