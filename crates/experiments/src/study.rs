use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use sugarscape_engine::{Config, Simulation};
use sugarscape_metrics::Metrics;
use tracing::instrument;

use crate::{Arm, Checkpoint, Error, Experiment, Manifest, Run, Shock};

/// What a stretch of simulation left behind.
#[derive(Clone, Default)]
pub(crate) struct History {
    pub(crate) rows: Vec<Metrics>,
    pub(crate) checkpoints: Vec<Checkpoint>,
}

/// An experiment being executed into a directory.
pub(crate) struct Study<'a> {
    experiment: &'a Experiment,
    directory: PathBuf,
}

impl<'a> Study<'a> {
    /// Run every arm on every seed and publish the results as `parent/name`.
    pub(crate) fn execute(
        experiment: &'a Experiment,
        source: &str,
        parent: &Path,
        workers: usize,
    ) -> Result<PathBuf, Error> {
        let published = parent.join(&experiment.name);
        if published.exists() {
            return Err(format!("{} already exists", published.display()).into());
        }
        let directory = parent.join(format!("{}.partial", experiment.name));
        if directory.exists() {
            fs::remove_dir_all(&directory)?;
        }
        for arm in &experiment.arms {
            fs::create_dir_all(directory.join(&arm.name))?;
        }
        fs::write(directory.join("experiment.toml"), source)?;

        let study = Self { experiment, directory };
        let mut seeds = study.run_seeds(workers)?;
        for (index, arm) in experiment.arms.iter().enumerate() {
            let manifest = Manifest {
                model: Simulation::VERSION,
                program: env!("CARGO_PKG_VERSION").into(),
                experiment: experiment.name.clone(),
                arm: arm.name.clone(),
                ticks: experiment.ticks,
                branch: experiment.branch,
                checkpoint: experiment.checkpoint,
                config: arm.config.clone(),
                shocks: arm.shocks.clone(),
                runs: seeds
                    .iter_mut()
                    .map(|runs| runs[index].take().expect("one run per arm"))
                    .collect(),
            };
            let text = serde_json::to_string_pretty(&manifest)?;
            fs::write(study.directory.join(&arm.name).join(Manifest::FILE), text)?;
        }
        fs::rename(&study.directory, &published)?;
        Ok(published)
    }

    /// Workers take whole seeds, so scheduling cannot reach any simulation.
    fn run_seeds(&self, workers: usize) -> Result<Vec<Vec<Option<Run>>>, Error> {
        let seeds: Vec<u64> = self.experiment.seeds().collect();
        let (next, failed) = (AtomicUsize::new(0), AtomicBool::new(false));
        let results: Vec<_> = seeds.iter().map(|_| Mutex::new(None)).collect();
        std::thread::scope(|scope| {
            for _ in 0..workers.clamp(1, seeds.len()) {
                scope.spawn(|| {
                    while !failed.load(Ordering::Relaxed) {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&seed) = seeds.get(index) else { break };
                        let result = self.run_seed(seed);
                        failed.fetch_or(result.is_err(), Ordering::Relaxed);
                        *results[index].lock().expect("no worker panicked") = Some(result);
                    }
                });
            }
        });
        let mut runs = Vec::with_capacity(seeds.len());
        for result in results {
            // Seeds are taken in order, so any gap lies behind the error that caused it.
            runs.push(result.into_inner()?.expect("every seed before a failure ran")?);
        }
        Ok(runs)
    }

    fn run_seed(&self, seed: u64) -> Result<Vec<Option<Run>>, Error> {
        let Experiment { branch, arms, .. } = self.experiment;
        let trunk = if *branch > 0 { Some(self.run_trunk(seed)?) } else { None };
        arms.iter().map(|arm| self.run_arm(arm, seed, trunk.as_ref()).map(Some)).collect()
    }

    /// Simulate the shared past once.
    #[instrument(parent = None, skip(self), err)]
    fn run_trunk(&self, seed: u64) -> Result<(Vec<u8>, History), Error> {
        let Experiment { branch, checkpoint, arms, .. } = self.experiment;
        let mut simulation = Simulation::new(Config { seed, ..arms[0].config.clone() })?;
        let history = Self::advance(&mut simulation, &[], *branch, *checkpoint)?;
        Ok((simulation.snapshot(), history))
    }

    #[instrument(parent = None, skip(self, arm, trunk), err, fields(arm = %arm.name))]
    fn run_arm(
        &self,
        arm: &Arm,
        seed: u64,
        trunk: Option<&(Vec<u8>, History)>,
    ) -> Result<Run, Error> {
        let Experiment { ticks, branch, checkpoint, .. } = *self.experiment;
        let (mut simulation, mut history) = match trunk {
            Some((snapshot, history)) => (Simulation::restore(snapshot)?, history.clone()),
            None => (Simulation::new(Config { seed, ..arm.config.clone() })?, History::default()),
        };
        // The branch point itself is a checkpoint only if a straight run would have made it one.
        if !branch.is_multiple_of(checkpoint) {
            history.checkpoints.pop();
        }
        let rest = Self::advance(&mut simulation, &arm.shocks, ticks, checkpoint)?;
        history.rows.extend(rest.rows);
        history.checkpoints.extend(rest.checkpoints);

        let files = self.directory.join(&arm.name);
        Metrics::write_parquet(&files.join(format!("{seed}.parquet")), &history.rows)?;
        fs::write(files.join(format!("{seed}.snapshot")), simulation.snapshot())?;
        let last = history.rows.pop().expect("a run has at least one tick");
        Ok(Run { seed, checkpoints: history.checkpoints, last })
    }

    /// Step until `end`, observing every tick.
    pub(crate) fn advance(
        simulation: &mut Simulation,
        shocks: &[Shock],
        end: u32,
        checkpoint: u32,
    ) -> Result<History, Error> {
        let mut history = History::default();
        while simulation.tick() < end {
            let shock = shocks.iter().find(|shock| shock.tick == simulation.tick());
            let flows = simulation.step(shock.map_or(0, |shock| shock.amount))?;
            let wealth = simulation.agents().iter().map(|agent| agent.wealth);
            let available = simulation.sugar().iter().map(|&sugar| u64::from(sugar)).sum();
            let tick = simulation.tick();
            history.rows.push(Metrics::measure(tick, wealth, available, &flows));
            if tick.is_multiple_of(checkpoint) || tick == end {
                let fingerprint = simulation.fingerprint();
                history.checkpoints.push(Checkpoint { tick, fingerprint });
            }
        }
        Ok(history)
    }
}
