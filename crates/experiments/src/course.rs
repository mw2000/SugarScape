use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use sugarscape_engine::{Config, Government, Simulation};
use sugarscape_metrics::Metrics;

use crate::{Arm, Checkpoint, Error, Experiment, Shock};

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
    /// Another policy, and the tick after which it holds.
    pub(crate) reform: Option<(u32, &'a Government)>,
    pub(crate) end: u32,
    /// Ticks between fingerprints. Zero takes none.
    pub(crate) checkpoint: u32,
    /// Ticks between observations. The last tick is always observed.
    pub(crate) every: u32,
    /// Set by whoever no longer wants the result.
    pub(crate) stop: Option<&'a AtomicBool>,
}

impl<'a> Course<'a> {
    pub(crate) fn new(shocks: &'a [Shock], end: u32, checkpoint: u32) -> Self {
        Self { shocks, reform: None, end, checkpoint, every: 1, stop: None }
    }

    /// Step until the end.
    pub(crate) fn follow(&self, simulation: &mut Simulation) -> Result<History, Error> {
        let mut history = History::default();
        while simulation.tick() < self.end {
            if self.stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
                return Err("stopped".into());
            }
            if let Some((_, policy)) = self.reform.filter(|(tick, _)| *tick == simulation.tick()) {
                simulation.enact(policy.clone())?;
            }
            let shock = self.shocks.iter().find(|shock| shock.tick == simulation.tick());
            let flows = simulation.step(shock.map_or(0, |shock| shock.amount))?;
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
        Ok(history)
    }
}

/// A seed's past before its arms part.
pub(crate) type Trunk = (Simulation, History);

impl Experiment {
    /// Live through what all arms of a seed share.
    pub(crate) fn past(&self, seed: u64, course: Course<'_>) -> Result<Trunk, Error> {
        let mut simulation = Simulation::new(Config { seed, ..self.arms[0].config.clone() })?;
        let mut history = Course { end: self.branch, ..course }.follow(&mut simulation)?;
        // The branch point is written down only if a straight run would have done so.
        if course.checkpoint > 0 && !self.branch.is_multiple_of(course.checkpoint) {
            history.checkpoints.pop();
        }
        if !self.branch.is_multiple_of(course.every) {
            history.rows.pop();
        }
        Ok((simulation, history))
    }

    /// Live through one arm, from the shared past if there is one.
    pub(crate) fn live(
        &self,
        arm: &Arm,
        seed: u64,
        trunk: Option<&Trunk>,
        course: Course<'_>,
    ) -> Result<Trunk, Error> {
        let (mut simulation, mut history) = match trunk {
            Some(trunk) => trunk.clone(),
            None => (Simulation::new(Config { seed, ..arm.config.clone() })?, History::default()),
        };
        let reform = self.reform(arm).map(|policy| (self.branch, policy));
        let rest = Course { shocks: &arm.shocks, reform, ..course }.follow(&mut simulation)?;
        history.rows.extend(rest.rows);
        history.checkpoints.extend(rest.checkpoints);
        Ok((simulation, history))
    }

    /// The policy an arm brings in at the branch, if it differs from the shared past's.
    pub(crate) fn reform<'a>(&self, arm: &'a Arm) -> Option<&'a Government> {
        let policy = arm.config.government.as_ref();
        policy
            .filter(|_| self.branch > 0 && arm.config.government != self.arms[0].config.government)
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
