use std::sync::atomic::AtomicBool;

use sugarscape_metrics::Metrics;
use tracing::instrument;

use crate::course::{Course, Trunk};
use crate::{Arm, Error, Experiment};

impl Experiment {
    /// Run every arm on every seed in memory. Gives the observed rows by seed, then by arm.
    ///
    /// Observes every so many ticks, and always the last. Flows in a row are those of its own tick,
    /// not of the ticks since the row before.
    ///
    /// # Errors
    ///
    /// Fails if `every` is zero, if a world cannot go on, or once `stop` is set.
    pub fn sample(
        &self,
        workers: usize,
        every: u32,
        stop: &AtomicBool,
    ) -> Result<Vec<Vec<Vec<Metrics>>>, Error> {
        if every == 0 {
            return Err("observe every 1 or more ticks".into());
        }
        let course = Course { every, stop: Some(stop), ..Course::new(&[], self.ticks, 0) };
        self.each_seed(workers, |seed| {
            let trunk = if self.branch > 0 { Some(self.sample_trunk(seed, course)?) } else { None };
            let arms = self.arms.iter();
            arms.map(|arm| self.sample_arm(arm, seed, trunk.as_ref(), course)).collect()
        })
    }

    #[instrument(parent = None, skip(self, course), err)]
    fn sample_trunk(&self, seed: u64, course: Course<'_>) -> Result<Trunk, Error> {
        self.past(seed, course)
    }

    #[instrument(parent = None, skip(self, arm, trunk, course), err, fields(arm = %arm.name))]
    fn sample_arm(
        &self,
        arm: &Arm,
        seed: u64,
        trunk: Option<&Trunk>,
        course: Course<'_>,
    ) -> Result<Vec<Metrics>, Error> {
        Ok(self.live(arm, seed, trunk, course)?.1.rows)
    }
}
