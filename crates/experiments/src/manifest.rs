use std::path::Path;

use serde::{Deserialize, Serialize};
use sugarscape_engine::{Config, Simulation};
use sugarscape_metrics::Metrics;
use tracing::instrument;

use crate::course::{Course, History};
use crate::{Error, Shock, Timed};

/// Identity of a state during a run.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Checkpoint {
    /// Completed ticks.
    pub tick: u32,
    /// BLAKE3 hash of the canonical state.
    pub fingerprint: String,
}

/// One seed of an arm.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Run {
    /// Seed of every draw.
    pub seed: u64,
    /// Fingerprints in tick order, ending with the last tick.
    pub checkpoints: Vec<Checkpoint>,
    /// Observations after the last tick.
    pub last: Metrics,
}

/// All that is needed to understand, compare, and replay an arm.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Version of the engine's transition.
    pub model: u32,
    /// Version of the program that wrote this.
    pub program: String,
    /// Study the arm belongs to.
    pub experiment: String,
    /// Arm.
    pub arm: String,
    /// Length of every run.
    pub ticks: u32,
    /// Shared prefix, before the arms diverged.
    pub branch: u32,
    /// Ticks between fingerprints.
    pub checkpoint: u32,
    /// World as founded. Its seed is replaced by each run's.
    pub config: Config,
    /// Shocks, in tick order.
    pub shocks: Vec<Shock>,
    /// Changes to the running world, in tick order.
    #[serde(default)]
    pub interventions: Vec<Timed>,
    /// One entry per seed.
    pub runs: Vec<Run>,
}

impl Manifest {
    pub(crate) const FILE: &str = "manifest.json";

    /// Load the manifest of an arm's result directory.
    ///
    /// # Errors
    ///
    /// Fails on a missing or malformed manifest, or one from another model version.
    pub fn load(directory: &Path) -> Result<Self, Error> {
        let path = directory.join(Self::FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let manifest: Self = serde_json::from_str(&text)?;
        if manifest.model != Simulation::VERSION {
            return Err(format!("{}: written by model {}", path.display(), manifest.model).into());
        }
        Ok(manifest)
    }

    /// Rerun every seed from tick zero and compare fingerprints.
    ///
    /// # Errors
    ///
    /// Names the first seed and interval in which the history diverges.
    pub(crate) fn replay(&self) -> Result<(), Error> {
        self.runs.iter().try_for_each(|run| self.replay_run(run))
    }

    #[instrument(parent = None, skip_all, err, fields(arm = %self.arm, seed = run.seed))]
    fn replay_run(&self, run: &Run) -> Result<(), Error> {
        let config = Config { seed: run.seed, ..self.config.clone() };
        let course = Course {
            shocks: &self.shocks,
            interventions: &self.interventions,
            ..Course::new(self.ticks, self.checkpoint)
        };
        let mut history = History::default();
        course.follow(&mut Simulation::new(config)?, self.ticks, &mut history)?;
        if history.checkpoints.len() != run.checkpoints.len() {
            return Err(format!("seed {}: the manifest lacks checkpoints", run.seed).into());
        }
        let mut agreed = 0;
        for (actual, recorded) in history.checkpoints.iter().zip(&run.checkpoints) {
            if actual != recorded {
                let (seed, tick) = (run.seed, actual.tick);
                return Err(
                    format!("seed {seed} diverges after tick {agreed}, by tick {tick}").into()
                );
            }
            agreed = actual.tick;
        }
        Ok(())
    }
}
