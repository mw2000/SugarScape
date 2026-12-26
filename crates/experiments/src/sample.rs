use std::sync::atomic::AtomicBool;

use sugarscape_metrics::Metrics;
use tracing::instrument;

use crate::course::Course;
use crate::{Error, Experiment};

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
        let course = Course { every, stop: Some(stop), ..Course::new(self.ticks, 0) };
        self.each_seed(workers, |seed| self.sample_seed(seed, course))
    }

    #[instrument(parent = None, skip(self, course), err)]
    fn sample_seed(&self, seed: u64, course: Course<'_>) -> Result<Vec<Vec<Metrics>>, Error> {
        let trunks = self.grow(seed, course)?;
        Ok(trunks.into_iter().map(|(_, history)| history.rows).collect())
    }
}
