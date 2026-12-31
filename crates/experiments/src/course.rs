use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use sugarscape_engine::{Config, Flows, Simulation};
use sugarscape_metrics::Metrics;

use crate::{Arm, Checkpoint, Error, Experiment, Shock, Timed};

/// What a stretch of simulation left behind.
#[derive(Clone, Default)]
pub(crate) struct History {
    pub(crate) rows: Vec<Metrics>,
    pub(crate) checkpoints: Vec<Checkpoint>,
}

/// What happens to a world from outside, and what is written down about it.
#[derive(Clone, Copy)]
pub(crate) struct Course<'a> {
    pub(crate) shocks: &'a [Shock],
    pub(crate) interventions: &'a [Timed],
    pub(crate) end: u32,
    /// Ticks between fingerprints. Zero takes none.
    pub(crate) checkpoint: u32,
    /// Ticks between observations. The last tick is always observed.
    pub(crate) every: u32,
    /// Set by whoever no longer wants the result.
    pub(crate) stop: Option<&'a AtomicBool>,
}

impl<'a> Course<'a> {
    pub(crate) fn new(end: u32, checkpoint: u32) -> Self {
        Self { shocks: &[], interventions: &[], end, checkpoint, every: 1, stop: None }
    }

    /// The course of an arm.
    pub(crate) fn of(self, arm: &'a Arm) -> Self {
        Self { shocks: &arm.shocks, interventions: &arm.interventions, ..self }
    }

    /// What reaches the world after some completed ticks.
    fn at(&self, tick: u32) -> (u32, &'a [Timed]) {
        let shock = self.shocks.iter().find(|shock| shock.tick == tick);
        let first = self.interventions.partition_point(|change| change.tick < tick);
        let last = self.interventions.partition_point(|change| change.tick <= tick);
        (shock.map_or(0, |shock| shock.amount), &self.interventions[first..last])
    }

    /// The changes that come after the world's completed ticks, then one tick with its shock.
    fn advance(&self, simulation: &mut Simulation) -> Result<Flows, Error> {
        let (shock, changes) = self.at(simulation.tick());
        for change in changes {
            simulation.intervene(&change.intervention)?;
        }
        Ok(simulation.step(shock)?)
    }

    /// Step until the end, or until an earlier tick, and write down what a straight run would.
    pub(crate) fn follow(
        &self,
        simulation: &mut Simulation,
        until: u32,
        history: &mut History,
    ) -> Result<(), Error> {
        assert!(until <= self.end, "a course ends at its end");
        while simulation.tick() < until {
            if self.stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
                return Err("stopped".into());
            }
            let flows = self.advance(simulation)?;
            let tick = simulation.tick();
            let is_last = tick == self.end;
            if is_last || tick.is_multiple_of(self.every) {
                history.rows.push(Metrics::observe(simulation, &flows));
            }
            if self.checkpoint > 0 && (is_last || tick.is_multiple_of(self.checkpoint)) {
                let fingerprint = simulation.fingerprint();
                history.checkpoints.push(Checkpoint { tick, fingerprint });
            }
        }
        Ok(())
    }
}

impl Arm {
    /// Advance a world of this arm by one tick, as a study does: the interventions due after its
    /// completed ticks, then the tick with its shock. Found the world as
    /// `Config { seed, ..arm.config.clone() }` to follow one run of the study.
    ///
    /// # Errors
    ///
    /// Passes on what the engine refuses.
    pub fn step(&self, simulation: &mut Simulation) -> Result<Flows, Error> {
        Course::new(0, 0).of(self).advance(simulation)
    }
}

/// A world and what it left behind.
pub(crate) type Trunk = (Simulation, History);

impl Experiment {
    /// Live through every arm of a seed. With a branch, arms share every stretch of the past on
    /// which their courses agree, so an arm that changes later than another branches off it.
    /// Gives the arms in order.
    pub(crate) fn grow(&self, seed: u64, course: Course<'_>) -> Result<Vec<Trunk>, Error> {
        let courses: Vec<Course<'_>> = self.arms.iter().map(|arm| course.of(arm)).collect();
        let found = |arm: &Arm| Simulation::new(Config { seed, ..arm.config.clone() });
        if self.branch == 0 {
            return self
                .arms
                .iter()
                .zip(&courses)
                .map(|(arm, course)| {
                    let (mut simulation, mut history) = (found(arm)?, History::default());
                    course.follow(&mut simulation, course.end, &mut history)?;
                    Ok((simulation, history))
                })
                .collect();
        }
        let mut done: Vec<Option<Trunk>> = self.arms.iter().map(|_| None).collect();
        let everyone: Vec<usize> = (0..self.arms.len()).collect();
        let mut pending = vec![(found(&self.arms[0])?, History::default(), everyone)];
        while let Some((mut simulation, mut history, group)) = pending.pop() {
            let leader = courses[group[0]];
            let split = Self::divergence(&courses, &group, simulation.tick(), course.end);
            leader.follow(&mut simulation, split.unwrap_or(course.end), &mut history)?;
            let Some(split) = split else {
                let (&last, others) = group.split_last().expect("a group has arms");
                for &arm in others {
                    done[arm] = Some((simulation.clone(), history.clone()));
                }
                done[last] = Some((simulation, history));
                continue;
            };
            // Arms that meet the same at the split stay together.
            let mut parts: Vec<Vec<usize>> = Vec::new();
            for &arm in &group {
                let same = parts
                    .iter_mut()
                    .find(|part| courses[part[0]].at(split) == courses[arm].at(split));
                match same {
                    Some(part) => part.push(arm),
                    None => parts.push(vec![arm]),
                }
            }
            assert!(parts.len() > 1, "arms part where their courses diverge");
            let (last, others) = parts.split_last().expect("a split has parts");
            for part in others {
                pending.push((simulation.clone(), history.clone(), part.clone()));
            }
            pending.push((simulation, history, last.clone()));
        }
        Ok(done.into_iter().map(|trunk| trunk.expect("every arm ran")).collect())
    }

    /// The first tick from `from` at which some arms of the group meet another course.
    fn divergence(courses: &[Course<'_>], group: &[usize], from: u32, end: u32) -> Option<u32> {
        let ticks = group.iter().flat_map(|&arm| {
            let course = courses[arm];
            let shocks = course.shocks.iter().map(|shock| shock.tick);
            shocks.chain(course.interventions.iter().map(|change| change.tick))
        });
        let mut ticks: Vec<u32> = ticks.filter(|tick| (from..end).contains(tick)).collect();
        ticks.sort_unstable();
        ticks.dedup();
        let leader = courses[group[0]];
        ticks
            .into_iter()
            .find(|&tick| group.iter().any(|&arm| courses[arm].at(tick) != leader.at(tick)))
    }

    /// Do some work for every seed. Workers take whole seeds, so scheduling cannot reach any
    /// simulation.
    pub(crate) fn each_seed<T: Send>(
        &self,
        workers: usize,
        work: impl Fn(u64) -> Result<T, Error> + Sync,
    ) -> Result<Vec<T>, Error> {
        let seeds: Vec<u64> = self.seeds().collect();
        let (next, failed) = (AtomicUsize::new(0), AtomicBool::new(false));
        let results: Vec<_> = seeds.iter().map(|_| Mutex::new(None)).collect();
        std::thread::scope(|scope| {
            for _ in 0..workers.clamp(1, seeds.len()) {
                scope.spawn(|| {
                    while !failed.load(Ordering::Relaxed) {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&seed) = seeds.get(index) else { break };
                        let result = work(seed);
                        failed.fetch_or(result.is_err(), Ordering::Relaxed);
                        *results[index].lock().expect("no worker panicked") = Some(result);
                    }
                });
            }
        });
        let mut done = Vec::with_capacity(seeds.len());
        for result in results {
            // Seeds are taken in order, so any gap lies behind the error that caused it.
            let result = result.into_inner().expect("no worker panicked");
            done.push(result.expect("every seed before a failure ran")?);
        }
        Ok(done)
    }
}
