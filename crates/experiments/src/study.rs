use std::fs;
use std::path::{Path, PathBuf};

use sugarscape_engine::Simulation;
use sugarscape_metrics::Metrics;
use tracing::instrument;

use crate::course::Course;
use crate::record::Record;
use crate::{Error, Experiment, Manifest, Run};

/// An experiment being executed into a directory.
pub(crate) struct Study<'a> {
    experiment: &'a Experiment,
    directory: PathBuf,
}

impl<'a> Study<'a> {
    /// The experiment file, as given, at the top of a study.
    pub(crate) const SOURCE: &'static str = "experiment.toml";

    /// Run every arm on every seed and publish the results as `parent/name`, sealed by a
    /// record of the command that wrote them.
    pub(crate) fn execute(
        experiment: &'a Experiment,
        source: &str,
        parent: &Path,
        workers: usize,
        command: &str,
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
        fs::write(directory.join(Self::SOURCE), source)?;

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
                shocks: arm.shocks.clone(),
                interventions: arm.interventions.clone(),
                runs: seeds
                    .iter_mut()
                    .map(|runs| runs[index].take().expect("one run per arm"))
                    .collect(),
            };
            let text = serde_json::to_string_pretty(&manifest)?;
            fs::write(study.directory.join(&arm.name).join(Manifest::FILE), text)?;
        }
        Record::seal(&study.directory, &published.display().to_string(), command, workers)?;
        fs::rename(&study.directory, &published)?;
        Ok(published)
    }

    /// Run every arm of a seed, then write their files.
    #[instrument(parent = None, skip(self), err)]
    fn run_seed(&self, seed: u64) -> Result<Vec<Option<Run>>, Error> {
        let Experiment { ticks, checkpoint, .. } = *self.experiment;
        let trunks = self.experiment.grow(seed, Course::new(ticks, checkpoint))?;
        let arms = self.experiment.arms.iter().zip(trunks);
        arms.map(|(arm, (simulation, mut history))| {
            let files = self.directory.join(&arm.name);
            Metrics::write_parquet(&files.join(format!("{seed}.parquet")), &history.rows)?;
            fs::write(files.join(format!("{seed}.snapshot")), simulation.snapshot())?;
            let last = history.rows.pop().expect("a run has at least one tick");
            Ok(Some(Run { seed, checkpoints: history.checkpoints, last }))
        })
        .collect()
    }
}
