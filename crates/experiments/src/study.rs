use std::fs;
use std::path::{Path, PathBuf};

use sugarscape_engine::Simulation;
use sugarscape_metrics::Metrics;
use tracing::instrument;

use crate::course::{Course, Trunk};
use crate::{Arm, Error, Experiment, Manifest, Run};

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
        let mut seeds = experiment.each_seed(workers, |seed| study.run_seed(seed))?;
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
                founding: experiment
                    .reform(arm)
                    .and_then(|_| experiment.arms[0].config.government.clone()),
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

    fn run_seed(&self, seed: u64) -> Result<Vec<Option<Run>>, Error> {
        let Experiment { branch, arms, .. } = self.experiment;
        let trunk = if *branch > 0 { Some(self.run_trunk(seed)?) } else { None };
        arms.iter().map(|arm| self.run_arm(arm, seed, trunk.as_ref()).map(Some)).collect()
    }

    fn course(&self) -> Course<'a> {
        Course::new(&[], self.experiment.ticks, self.experiment.checkpoint)
    }

    /// Simulate the shared past once.
    #[instrument(parent = None, skip(self), err)]
    fn run_trunk(&self, seed: u64) -> Result<Trunk, Error> {
        self.experiment.past(seed, self.course())
    }

    #[instrument(parent = None, skip(self, arm, trunk), err, fields(arm = %arm.name))]
    fn run_arm(&self, arm: &Arm, seed: u64, trunk: Option<&Trunk>) -> Result<Run, Error> {
        let (simulation, mut history) = self.experiment.live(arm, seed, trunk, self.course())?;
        let files = self.directory.join(&arm.name);
        Metrics::write_parquet(&files.join(format!("{seed}.parquet")), &history.rows)?;
        fs::write(files.join(format!("{seed}.snapshot")), simulation.snapshot())?;
        let last = history.rows.pop().expect("a run has at least one tick");
        Ok(Run { seed, checkpoints: history.checkpoints, last })
    }
}
