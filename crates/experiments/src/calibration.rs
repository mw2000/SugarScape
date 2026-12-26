use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use sugarscape_engine::Config;
use sugarscape_metrics::{Latin, Metrics, Paired, Values};
use toml::{Table, Value};
use tracing::instrument;

use crate::{Arm, Error, Experiment};

/// A calibration by the simulated method of moments, validated.
///
/// Every candidate runs on the same seeds, so that differences between candidates are not
/// differences of luck. A world is one observation: its moments are means over its ticks after
/// `settle`, and every spread here is a spread between worlds. Statistics describe the worlds that
/// survive, as data describe an economy that did; a candidate where most worlds die out has none.
#[derive(Debug)]
pub struct Calibration {
    name: String,
    ticks: u32,
    settle: u32,
    every: u32,
    seed: u64,
    replications: u32,
    design: u32,
    starts: u32,
    world: Table,
    parameters: Vec<Parameter>,
    moments: Vec<Moment>,
    /// Worlds that the data stand for: one for a real economy, more for a simulated truth.
    data_worlds: u32,
    truth: Option<Truth>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    name: String,
    ticks: u32,
    settle: u32,
    #[serde(default = "File::every")]
    every: u32,
    seed: u64,
    replications: u32,
    design: u32,
    #[serde(default = "File::starts")]
    starts: u32,
    #[serde(default)]
    world: Table,
    data: Option<String>,
    truth: Option<Truth>,
    parameters: Vec<Parameter>,
    moments: Vec<Wanted>,
}

impl File {
    fn every() -> u32 {
        1
    }

    fn starts() -> u32 {
        3
    }
}

/// A whole-number setting to estimate, and the range to search.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Parameter {
    /// A name as in `[world]`, or a dotted path into a table or a range: `lifespan.1`.
    setting: String,
    low: u32,
    high: u32,
}

/// Settings that generate the data in place of an economy, on seeds of their own.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Truth {
    seed: u64,
    replications: u32,
    values: BTreeMap<String, u32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wanted {
    metric: String,
    data: Option<String>,
    #[serde(default)]
    held_out: bool,
}

#[derive(Debug)]
struct Moment {
    metric: &'static str,
    held_out: bool,
    /// What the data say, unknown until a truth has run.
    value: f64,
    source: String,
}

/// One candidate's worlds: a value of every moment in every world, by seed. A world that died out,
/// or that has no value of some moment, has a missing value.
#[derive(Clone, Debug)]
struct Run {
    point: Vec<u32>,
    worlds: Vec<Vec<f64>>,
    /// Why the candidate has no worlds, if it has none.
    refused: Option<String>,
}

/// What a calibration found.
#[derive(Debug, Serialize)]
pub struct Estimate {
    /// Name of the calibration.
    pub name: String,
    /// Worlds per candidate.
    pub worlds: u32,
    /// Worlds that the data stand for.
    pub data_worlds: u32,
    /// Worlds at the estimate with every moment, which its statistics describe.
    pub survivors: u32,
    /// Weighted squared distance of the targets from the data at the estimate.
    pub objective: f64,
    /// The objective at the truth, on the calibration's seeds, when the data were simulated. Below
    /// `objective`, the search missed a better point; above it, noise moved the minimum.
    pub truth_objective: Option<f64>,
    /// Whether the search ended at its limit rather than at a local minimum.
    pub stopped: bool,
    /// Every parameter.
    pub parameters: Vec<Estimated>,
    /// Every moment, targets and held out.
    pub moments: Vec<Fitted>,
    /// Every candidate run, in order.
    pub evaluations: Vec<Evaluation>,
}

/// One parameter at the estimate.
#[derive(Debug, Serialize)]
pub struct Estimated {
    /// The setting.
    pub setting: String,
    /// Bottom of the search.
    pub low: u32,
    /// Top of the search.
    pub high: u32,
    /// The value that generated the data, when they were simulated.
    pub truth: Option<u32>,
    /// The estimate.
    pub estimate: u32,
    /// Whether the estimate lies on the edge of the range, where the minimum may lie beyond it and
    /// the standard error does not apply.
    pub edge: bool,
    /// Asymptotic standard error, in units of the setting. Missing when the moments do not
    /// separate the parameters.
    pub error: Option<f64>,
    /// Whether the target moments pin it down; see `reason` when not.
    pub identified: bool,
    /// Why it is not identified.
    pub reason: Option<String>,
    /// How each target moment changes per unit of the setting, measured over worlds.
    pub effects: Vec<Effect>,
}

/// Change of a moment per unit of a parameter, from paired worlds on either side of the estimate.
#[derive(Debug, Serialize)]
pub struct Effect {
    /// The moment.
    pub metric: String,
    /// Mean change per unit.
    pub slope: f64,
    /// Half the width of its 95% interval over worlds.
    pub margin: f64,
}

/// One moment at the estimate.
#[derive(Debug, Serialize)]
pub struct Fitted {
    /// The metric.
    pub metric: String,
    /// Whether the search ignored it.
    pub held_out: bool,
    /// What the data say.
    pub data: f64,
    /// Where the data come from.
    pub source: String,
    /// Mean over the surviving worlds at the estimate.
    pub mean: f64,
    /// Standard deviation between those worlds.
    pub deviation: f64,
    /// Half the width of the 95% interval that the data would fall in if the model at the estimate
    /// had made them: the spread of the data's own worlds and of the mean.
    pub range: f64,
    /// Whether the data fall in that interval.
    pub inside: bool,
}

/// One candidate and its result.
#[derive(Debug, Serialize)]
pub struct Evaluation {
    /// Value of every parameter.
    pub point: Vec<u32>,
    /// Weighted distance from the data. Missing where most worlds died out or the settings were
    /// invalid.
    pub objective: Option<f64>,
    /// Worlds with every moment.
    pub survivors: u32,
    /// Why there is no objective, or how many worlds died out.
    pub note: Option<String>,
}

impl Run {
    /// The worlds with every moment.
    fn survivors(&self) -> Vec<Vec<f64>> {
        let whole = |world: &&Vec<f64>| world.iter().all(|value| value.is_finite());
        self.worlds.iter().filter(whole).cloned().collect()
    }

    /// Whether most worlds, and at least two, have every moment. The moments of a candidate are
    /// those of its survivors.
    fn is_feasible(&self) -> bool {
        let survivors = self.survivors().len();
        self.refused.is_none() && survivors >= 2 && 2 * survivors > self.worlds.len()
    }

    fn note(&self) -> Option<String> {
        let dead = self.worlds.len() - self.survivors().len();
        self.refused.clone().or_else(|| {
            (dead > 0).then(|| format!("{dead} of {} worlds died out", self.worlds.len()))
        })
    }
}

impl Calibration {
    /// Version of the file format.
    pub const VERSION: u32 = 1;
    /// Most parameters.
    pub const PARAMETERS_MAX: usize = 8;
    /// Most moments.
    pub const MOMENTS_MAX: usize = 16;
    /// Most points of the starting design.
    pub const DESIGN_MAX: u32 = 256;
    /// Most candidates a calibration runs, to bound its time.
    pub const EVALUATIONS_MAX: usize = 1_024;
    /// Candidates run together, to bound the memory of their histories.
    const BATCH: usize = 16;
    /// Smallest pivot, relative to the largest diagonal entry, that counts as information.
    const SINGULAR: f64 = 1e-10;

    /// Read and validate a calibration. A `data` file is read relative to `directory`.
    ///
    /// # Errors
    ///
    /// Describes the first problem that would keep the calibration from running.
    pub fn parse(text: &str, directory: &Path) -> Result<Self, Error> {
        let file: File = toml::from_str(text)?;
        let checks = [
            (file.version == Self::VERSION, "unsupported calibration version"),
            ((1..=Experiment::TICKS_MAX).contains(&file.ticks), "ticks out of range"),
            (file.settle < file.ticks, "settle must come before the last tick"),
            (file.every >= 1, "observe every 1 or more ticks"),
            (
                (2..=Experiment::REPLICATIONS_MAX).contains(&file.replications),
                "replications must be at least 2, to measure a spread",
            ),
            (file.seed.checked_add(file.replications.into()).is_some(), "seeds overflow"),
            ((1..=Self::DESIGN_MAX).contains(&file.design), "design out of range"),
            ((1..=file.design).contains(&file.starts), "starts must be from 1 to the design"),
            ((1..=Self::PARAMETERS_MAX).contains(&file.parameters.len()), "give 1 to 8 parameters"),
            ((1..=Self::MOMENTS_MAX).contains(&file.moments.len()), "give 1 to 16 moments"),
            (file.moments.iter().any(|moment| !moment.held_out), "no moment is a target"),
            (!file.world.contains_key("seed"), "set the seed at the top level, not in a world"),
            (file.data.is_some() != file.truth.is_some(), "give either data or a truth"),
        ];
        if let Some((_, broken)) = checks.iter().find(|(holds, _)| !holds) {
            return Err((*broken).into());
        }
        let settings: BTreeSet<_> = file.parameters.iter().map(|p| p.setting.as_str()).collect();
        if settings.len() != file.parameters.len() {
            return Err("a setting is estimated twice".into());
        }
        for parameter in &file.parameters {
            if parameter.low >= parameter.high {
                return Err(format!("{}: low must be below high", parameter.setting).into());
            }
            for corner in [parameter.low, parameter.high] {
                let mut world = file.world.clone();
                Self::assign(&mut world, &parameter.setting, corner)?;
                Config::deserialize(Value::Table(world))
                    .map_err(|error| format!("{}: {error}", parameter.setting))?;
            }
        }
        let base = Config::deserialize(Value::Table(file.world.clone()))?;
        let data = match &file.data {
            Some(path) => {
                let path = directory.join(path);
                let text = std::fs::read_to_string(&path)
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                text.parse::<Table>().map_err(|error| format!("{}: {error}", path.display()))?
            }
            None => Table::new(),
        };
        let mut moments = Vec::new();
        for wanted in &file.moments {
            moments.push(Self::moment(wanted, &base, &data, file.truth.is_some())?);
        }
        if moments.iter().map(|m| m.metric).collect::<BTreeSet<_>>().len() != moments.len() {
            return Err("a metric is compared twice".into());
        }
        let data_worlds = match &file.truth {
            Some(truth) => Self::check_truth(truth, &file)?,
            None => 1,
        };
        Ok(Self {
            name: file.name,
            ticks: file.ticks,
            settle: file.settle,
            every: file.every,
            seed: file.seed,
            replications: file.replications,
            design: file.design,
            starts: file.starts,
            world: file.world,
            parameters: file.parameters,
            moments,
            data_worlds,
            truth: file.truth,
        })
    }

    fn moment(
        wanted: &Wanted,
        base: &Config,
        data: &Table,
        simulated: bool,
    ) -> Result<Moment, Error> {
        let name = &wanted.metric;
        let metric = Metrics::names().into_iter().find(|known| known == name);
        let metric = metric.ok_or_else(|| format!("there is no metric {name:?}"))?;
        if !Metrics::meaningful(base).contains(&metric) {
            return Err(format!("{metric} has no meaning in this world").into());
        }
        match (&wanted.data, simulated) {
            (None, true) => Ok(Moment {
                metric,
                held_out: wanted.held_out,
                value: f64::NAN,
                source: "the truth".into(),
            }),
            (Some(key), false) => {
                let entry = data.get(key).and_then(Value::as_table);
                let entry = entry.ok_or_else(|| format!("{metric}: the data have no {key}"))?;
                let value = entry.get("value").and_then(Value::as_float);
                let value = value.filter(|value| value.is_finite());
                let value = value.ok_or_else(|| format!("{metric}: {key} has no finite value"))?;
                let source = ["source", "year"].map(|field| {
                    entry
                        .get(field)
                        .map_or(String::new(), |v| v.as_str().map_or(v.to_string(), str::to_owned))
                });
                Ok(Moment {
                    metric,
                    held_out: wanted.held_out,
                    value,
                    source: format!("{key}: {}, {}", source[0], source[1]),
                })
            }
            (Some(_), true) => Err(format!("{metric}: a truth makes its own data").into()),
            (None, false) => Err(format!("{metric}: name its entry in the data").into()),
        }
    }

    fn check_truth(truth: &Truth, file: &File) -> Result<u32, Error> {
        let settings: BTreeSet<_> = file.parameters.iter().map(|p| p.setting.as_str()).collect();
        if !truth.values.keys().map(String::as_str).eq(settings.iter().copied()) {
            return Err("the truth must set every parameter and nothing else".into());
        }
        for parameter in &file.parameters {
            let value = truth.values[&parameter.setting];
            if !(parameter.low..=parameter.high).contains(&value) {
                return Err(
                    format!("the truth of {} is outside its range", parameter.setting).into()
                );
            }
        }
        let end = truth.seed.checked_add(truth.replications.into()).ok_or("seeds overflow")?;
        let ours = file.seed..file.seed + u64::from(file.replications);
        if !(1..=Experiment::REPLICATIONS_MAX).contains(&truth.replications) {
            return Err("truth replications out of range".into());
        }
        // Shared seeds would share luck with the estimation, and recover the truth too easily.
        if truth.seed < ours.end && ours.start < end {
            return Err("the truth's seeds overlap the calibration's".into());
        }
        Ok(truth.replications)
    }

    /// Set a whole number in a world: `regrowth`, `government.transfer`, or `lifespan.1`.
    fn assign(world: &mut Table, setting: &str, value: u32) -> Result<(), Error> {
        let not_found = || format!("{setting} is not a setting of the world");
        let mut keys: Vec<&str> = setting.split('.').collect();
        let index = match keys.last().map(|last| last.parse::<usize>()) {
            Some(Ok(index)) if keys.len() > 1 => keys.pop().map(|_| index),
            _ => None,
        };
        let last = keys.pop().ok_or_else(not_found)?;
        let mut table = world;
        for key in keys {
            let inner = table.entry(key).or_insert_with(|| Value::Table(Table::new()));
            table = inner.as_table_mut().ok_or_else(not_found)?;
        }
        let number = Value::Integer(value.into());
        match index {
            None => drop(table.insert(last.into(), number)),
            Some(index) => {
                let range = table.get_mut(last).and_then(Value::as_array_mut);
                let range = range.ok_or_else(|| format!("{setting}: give {last} in [world]"))?;
                *range.get_mut(index).ok_or_else(not_found)? = number;
            }
        }
        Ok(())
    }

    /// Search, then measure the estimate. The number of `workers` does not change the result.
    ///
    /// # Errors
    ///
    /// Fails if most worlds of the truth die out, if they do at every point of the design, if a target never
    /// varies, or once `stop` is set.
    #[instrument(skip_all, fields(calibration = %self.name), err)]
    pub fn estimate(mut self, workers: usize, stop: &AtomicBool) -> Result<Estimate, Error> {
        if let Some(truth) = &self.truth {
            let point: Vec<u32> =
                self.parameters.iter().map(|p| truth.values[&p.setting]).collect();
            let replications = truth.replications;
            let seed = truth.seed;
            let run = self.run(&[point], seed, replications, workers, stop)?.remove(0);
            if !run.is_feasible() {
                return Err("most worlds of the truth died out, or it cannot run".into());
            }
            // The data are what survived: an economy that died out reports nothing.
            let survivors = run.survivors();
            for (moment, mean) in self.moments.iter_mut().zip(Self::means(&survivors)) {
                moment.value = mean;
            }
            self.data_worlds = u32::try_from(survivors.len())?;
        }

        let mut runs: Vec<Run> = Vec::new();
        let design = Latin { factors: u32::try_from(self.parameters.len())?, points: self.design };
        let points: Vec<Vec<u32>> = design
            .sample(self.seed)?
            .iter()
            .map(|unit| self.parameters.iter().zip(unit).map(|(p, &u)| Self::level(u, p)).collect())
            .collect();
        self.extend(&mut runs, &points, workers, stop)?;
        let weights = self.weights(&runs)?;
        let objective = |run: &Run| self.objective(run, &weights);

        let mut ranked: Vec<(usize, f64)> =
            (0..runs.len()).filter_map(|index| Some((index, objective(&runs[index])?))).collect();
        ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
        if ranked.is_empty() {
            return Err("most worlds died out at every point of the design".into());
        }
        let mut ends = Vec::new();
        let mut stopped = false;
        for &(start, _) in ranked.iter().take(self.starts as usize) {
            let (end, limited) = self.descend(&mut runs, start, &objective, workers, stop)?;
            ends.push(end);
            stopped |= limited;
        }
        let best = Self::best_of(&runs, &ends, &objective);
        let truth = self.truth.as_ref().map(|truth| {
            self.parameters.iter().map(|p| truth.values[&p.setting]).collect::<Vec<u32>>()
        });
        if let Some(point) = &truth {
            self.extend(&mut runs, std::slice::from_ref(point), workers, stop)?;
        }
        let truth_objective =
            truth.and_then(|point| runs.iter().find(|run| run.point == point).and_then(objective));
        let center = runs[best].clone();
        let parameters = self.measure(&center, &mut runs, &weights, workers, stop)?;
        let moments = self.fit(&center);
        let evaluations = runs
            .iter()
            .map(|run| Evaluation {
                point: run.point.clone(),
                objective: objective(run),
                survivors: u32::try_from(run.survivors().len()).expect("worlds fit u32"),
                note: run.note(),
            })
            .collect();
        Ok(Estimate {
            name: self.name.clone(),
            worlds: self.replications,
            data_worlds: self.data_worlds,
            survivors: u32::try_from(center.survivors().len())?,
            objective: objective(&center).expect("the estimate is feasible"),
            truth_objective,
            stopped,
            parameters,
            moments,
            evaluations,
        })
    }

    /// A point of the unit interval as a whole number in a range, each equally likely.
    fn level(unit: f64, parameter: &Parameter) -> u32 {
        let span = parameter.high - parameter.low;
        let scaled = unit * (f64::from(span) + 1.0);
        // The largest whole offset not above the scaled point, without a cast that truncates. It
        // lies in `below..=above`.
        let (mut below, mut above) = (0, span);
        while below < above {
            let middle = above - (above - below) / 2;
            if f64::from(middle) <= scaled {
                below = middle;
            } else {
                above = middle - 1;
            }
        }
        parameter.low + below
    }

    /// Run the points not yet run.
    fn extend(
        &self,
        runs: &mut Vec<Run>,
        points: &[Vec<u32>],
        workers: usize,
        stop: &AtomicBool,
    ) -> Result<(), Error> {
        let mut fresh: Vec<Vec<u32>> = Vec::new();
        for point in points {
            if !runs.iter().any(|run| run.point == *point) && !fresh.contains(point) {
                fresh.push(point.clone());
            }
        }
        for batch in fresh.chunks(Self::BATCH) {
            runs.extend(self.run(batch, self.seed, self.replications, workers, stop)?);
        }
        Ok(())
    }

    /// Run some points on consecutive seeds, and reduce every world to its moments.
    fn run(
        &self,
        points: &[Vec<u32>],
        seed: u64,
        replications: u32,
        workers: usize,
        stop: &AtomicBool,
    ) -> Result<Vec<Run>, Error> {
        let mut arms = Vec::new();
        let mut runs = Vec::new();
        for point in points {
            let mut world = self.world.clone();
            for (parameter, &value) in self.parameters.iter().zip(point) {
                Self::assign(&mut world, &parameter.setting, value)?;
            }
            let config = Config::deserialize(Value::Table(world))?;
            let refused = config.validate().err().map(|error| error.to_string());
            if refused.is_none() {
                arms.push(Arm {
                    name: format!("point-{}", arms.len()),
                    config,
                    shocks: Vec::new(),
                    interventions: Vec::new(),
                });
            }
            runs.push(Run { point: point.clone(), worlds: Vec::new(), refused });
        }
        let experiment = Experiment {
            name: self.name.clone(),
            ticks: self.ticks,
            seed,
            replications,
            branch: 0,
            checkpoint: 1,
            arms,
        };
        let rows = if experiment.arms.is_empty() {
            Vec::new()
        } else {
            experiment.sample(workers, self.every, stop)?
        };
        let mut valid = runs.iter_mut().filter(|run| run.refused.is_none());
        for (arm, run) in valid.by_ref().enumerate() {
            run.worlds = rows.iter().map(|arms| self.reduce(&arms[arm])).collect();
        }
        Ok(runs)
    }

    /// The moments of one world: means over the ticks after settling. Missing if any is missing.
    fn reduce(&self, rows: &[Metrics]) -> Vec<f64> {
        let settled: Vec<Metrics> =
            rows.iter().filter(|row| row.tick > self.settle).cloned().collect();
        self.moments
            .iter()
            .map(|moment| {
                let values = match Metrics::column(moment.metric, &settled) {
                    Some(Values::Reals(values)) => values,
                    Some(Values::Counts(counts)) => {
                        counts.iter().map(|&count| Self::number(count)).collect()
                    }
                    None => vec![f64::NAN],
                };
                values.iter().sum::<f64>() / Self::number(values.len() as u64)
            })
            .collect()
    }

    fn number(count: u64) -> f64 {
        f64::from(u32::try_from(count).expect("counts of rows and units in a calibration fit u32"))
    }

    fn means(worlds: &[Vec<f64>]) -> Vec<f64> {
        let count = Self::number(worlds.len() as u64);
        let width = worlds.first().map_or(0, Vec::len);
        (0..width).map(|k| worlds.iter().map(|world| world[k]).sum::<f64>() / count).collect()
    }

    /// Weights of the targets: one over their variance between worlds, averaged over the design.
    fn weights(&self, runs: &[Run]) -> Result<Vec<f64>, Error> {
        let alive: Vec<Vec<Vec<f64>>> =
            runs.iter().filter(|run| run.is_feasible()).map(Run::survivors).collect();
        if alive.is_empty() {
            return Err("most worlds died out at every point of the design".into());
        }
        let mut weights = Vec::new();
        for (k, moment) in self.moments.iter().enumerate() {
            let variances = alive.iter().map(|worlds| Self::covariance(worlds, k, k));
            let variance = variances.sum::<f64>() / Self::number(alive.len() as u64);
            if moment.held_out {
                weights.push(0.0);
            } else if variance > 0.0 {
                weights.push(1.0 / variance);
            } else {
                return Err(format!(
                    "{} never varies between worlds; it cannot be a target",
                    moment.metric
                )
                .into());
            }
        }
        Ok(weights)
    }

    fn covariance(worlds: &[Vec<f64>], a: usize, b: usize) -> f64 {
        let means = Self::means(worlds);
        let products = worlds.iter().map(|world| (world[a] - means[a]) * (world[b] - means[b]));
        products.sum::<f64>() / (Self::number(worlds.len() as u64) - 1.0)
    }

    /// Weighted squared distance of the targets from the data. Held-out moments weigh nothing.
    fn objective(&self, run: &Run, weights: &[f64]) -> Option<f64> {
        if !run.is_feasible() {
            return None;
        }
        let means = Self::means(&run.survivors());
        let terms = self.moments.iter().zip(&means).zip(weights);
        Some(terms.map(|((moment, mean), weight)| weight * (mean - moment.value).powi(2)).sum())
    }

    /// The run with the smallest objective among some, the first of equals.
    fn best_of(runs: &[Run], among: &[usize], objective: &impl Fn(&Run) -> Option<f64>) -> usize {
        let value = |index: usize| objective(&runs[index]).unwrap_or(f64::INFINITY);
        let mut best = among[0];
        for &index in among {
            if value(index) < value(best) {
                best = index;
            }
        }
        best
    }

    /// Compass search on whole numbers: move to the best improving neighbor at the current steps,
    /// halve the steps when none improves, and end when steps of one improve nothing. Gives the
    /// end, and whether the limit of candidates cut the search short.
    fn descend(
        &self,
        runs: &mut Vec<Run>,
        start: usize,
        objective: &impl Fn(&Run) -> Option<f64>,
        workers: usize,
        stop: &AtomicBool,
    ) -> Result<(usize, bool), Error> {
        let mut best = start;
        let mut steps: Vec<u32> =
            self.parameters.iter().map(|p| ((p.high - p.low) / 4).max(1)).collect();
        'search: loop {
            let here = runs[best].point.clone();
            // Moves along one axis first; along two at once only when none of those improves,
            // which follows a ridge where two settings trade off.
            for pairs in [false, true] {
                let around = self.around(&here, &steps, pairs);
                if runs.len() + around.len() > Self::EVALUATIONS_MAX {
                    return Ok((best, true));
                }
                self.extend(runs, &around, workers, stop)?;
                let neighbors: Vec<usize> =
                    (0..runs.len()).filter(|&index| around.contains(&runs[index].point)).collect();
                if neighbors.is_empty() {
                    continue;
                }
                let better = Self::best_of(runs, &neighbors, objective);
                let value = |index: usize| objective(&runs[index]).unwrap_or(f64::INFINITY);
                if value(better) < value(best) {
                    best = better;
                    continue 'search;
                }
            }
            if steps.iter().all(|&step| step == 1) {
                return Ok((best, false));
            }
            for step in &mut steps {
                *step = (*step / 2).max(1);
            }
        }
    }

    /// Points a step away from `here`: along every axis, or along every pair of axes at once.
    fn around(&self, here: &[u32], steps: &[u32], pairs: bool) -> Vec<Vec<u32>> {
        let shift = |index: usize, up: bool| {
            let (value, parameter) = (here[index], &self.parameters[index]);
            if up {
                value.saturating_add(steps[index]).min(parameter.high)
            } else {
                value.saturating_sub(steps[index]).max(parameter.low)
            }
        };
        let count = self.parameters.len();
        let mut points = Vec::new();
        for first in 0..count {
            for up in [false, true] {
                if !pairs {
                    let mut point = here.to_vec();
                    point[first] = shift(first, up);
                    points.push(point);
                    continue;
                }
                for second in first + 1..count {
                    for other in [false, true] {
                        let mut point = here.to_vec();
                        point[first] = shift(first, up);
                        point[second] = shift(second, other);
                        if point[first] != here[first] && point[second] != here[second] {
                            points.push(point);
                        }
                    }
                }
            }
        }
        points.retain(|point| point.as_slice() != here);
        points
    }

    /// Slopes, standard errors, and identification at the estimate.
    fn measure(
        &self,
        center: &Run,
        runs: &mut Vec<Run>,
        weights: &[f64],
        workers: usize,
        stop: &AtomicBool,
    ) -> Result<Vec<Estimated>, Error> {
        let targets: Vec<usize> =
            (0..self.moments.len()).filter(|&k| !self.moments[k].held_out).collect();
        let mut sides = Vec::new();
        for (index, parameter) in self.parameters.iter().enumerate() {
            let reach = ((parameter.high - parameter.low) / 5).max(1);
            let mut lower = center.point.clone();
            let mut upper = center.point.clone();
            lower[index] = lower[index].saturating_sub(reach).max(parameter.low);
            upper[index] = upper[index].saturating_add(reach).min(parameter.high);
            sides.push([lower, upper]);
        }
        self.extend(runs, &sides.concat(), workers, stop)?;
        let find =
            |point: &Vec<u32>| runs.iter().find(|run| run.point == *point).expect("run above");

        // Slopes of the targets by parameter, with their intervals over paired worlds.
        let mut effects = Vec::new();
        for (index, [lower, upper]) in sides.iter().enumerate() {
            let (below, above) = (find(lower), find(upper));
            let width = f64::from(upper[index] - lower[index]);
            let mut slopes = Vec::new();
            for &k in &targets {
                // Seeds on which both sides survived, so that luck cancels.
                let differences: Vec<f64> = above
                    .worlds
                    .iter()
                    .zip(&below.worlds)
                    .map(|(a, b)| (a[k] - b[k]) / width)
                    .filter(|difference| difference.is_finite())
                    .collect();
                let feasible = below.is_feasible() && above.is_feasible();
                let paired = Paired::estimate(&differences).filter(|_| feasible);
                let effect = Effect {
                    metric: self.moments[k].metric.into(),
                    slope: paired.map_or(f64::NAN, |paired| paired.mean),
                    margin: paired.map_or(f64::NAN, |paired| paired.margin),
                };
                slopes.push(effect);
            }
            effects.push(slopes);
        }

        let errors = self.errors(center, &targets, &effects, weights);
        let mut estimated = Vec::new();
        for (index, parameter) in self.parameters.iter().enumerate() {
            let error = errors[index].filter(|error| error.is_finite());
            let half_range = f64::from(parameter.high - parameter.low) / 2.0;
            let reason = if effects[index].iter().any(|effect| effect.slope.is_nan()) {
                Some("most worlds died out next to the estimate".to_owned())
            } else if !Self::responds(&effects[index]) {
                Some("no target moves measurably when it changes".to_owned())
            } else if error.is_none() {
                Some("the targets do not separate it from the other parameters".to_owned())
            } else if error.is_some_and(|error| 1.96 * error > half_range) {
                Some("its 95% interval is wider than its range".to_owned())
            } else {
                None
            };
            estimated.push(Estimated {
                setting: parameter.setting.clone(),
                low: parameter.low,
                high: parameter.high,
                truth: self.truth.as_ref().map(|truth| truth.values[&parameter.setting]),
                estimate: center.point[index],
                edge: [parameter.low, parameter.high].contains(&center.point[index]),
                error,
                identified: reason.is_none(),
                reason,
                effects: std::mem::take(&mut effects[index]),
            });
        }
        Ok(estimated)
    }

    /// Whether some target moves measurably with a parameter.
    fn responds(effects: &[Effect]) -> bool {
        effects.iter().any(|effect| effect.slope.abs() > effect.margin)
    }

    /// Standard error of every parameter, nothing for those that move no target.
    fn errors(
        &self,
        center: &Run,
        targets: &[usize],
        effects: &[Vec<Effect>],
        weights: &[f64],
    ) -> Vec<Option<f64>> {
        let survivors = center.survivors();
        // The sandwich of the simulated method of moments: A^-1 B A^-1 (1 / data + 1 / simulated),
        // with A = G'WG, B = G'W Omega W G, and Omega the covariance of targets between worlds.
        // Parameters that move no target are held at their estimates, so they leave A regular.
        let responds =
            |j: usize| effects[j].iter().any(|effect| effect.slope.abs() > effect.margin);
        let free: Vec<usize> = (0..self.parameters.len()).filter(|&j| responds(j)).collect();
        let g: Vec<Vec<f64>> = (0..targets.len())
            .map(|row| free.iter().map(|&j| effects[j][row].slope).collect())
            .collect();
        let wg: Vec<Vec<f64>> = targets
            .iter()
            .zip(&g)
            .map(|(&k, row)| row.iter().map(|value| weights[k] * value).collect())
            .collect();
        let omega: Vec<Vec<f64>> = targets
            .iter()
            .map(|&a| targets.iter().map(|&b| Self::covariance(&survivors, a, b)).collect())
            .collect();
        let a = Self::cross(&g, &wg);
        let omega_wg: Vec<Vec<f64>> = omega
            .iter()
            .map(|row| {
                (0..free.len()).map(|j| row.iter().zip(&wg).map(|(o, h)| o * h[j]).sum()).collect()
            })
            .collect();
        let b = Self::cross(&wg, &omega_wg);
        let simulated = Self::number(survivors.len() as u64);
        let scale = 1.0 / f64::from(self.data_worlds) + 1.0 / simulated;
        let variance = Self::invert(&a).map(|inverse| {
            let left = Self::multiply(&inverse, &b);
            Self::multiply(&left, &inverse)
        });

        (0..self.parameters.len())
            .map(|index| {
                let place = free.iter().position(|&j| j == index)?;
                variance.as_ref().map(|v| (v[place][place] * scale).sqrt())
            })
            .collect()
    }

    /// Every moment at the estimate, with the interval the data would fall in if the model at the
    /// estimate had made them.
    fn fit(&self, center: &Run) -> Vec<Fitted> {
        let survivors = center.survivors();
        let means = Self::means(&survivors);
        self.moments
            .iter()
            .enumerate()
            .map(|(k, moment)| {
                let values: Vec<f64> = survivors.iter().map(|world| world[k]).collect();
                let deviation = Self::covariance(&survivors, k, k).sqrt();
                // The margin of a mean over R worlds is t * sd / sqrt R; the data add their own worlds.
                let margin = Paired::estimate(&values).map_or(f64::NAN, |paired| paired.margin);
                let ratio = Self::number(survivors.len() as u64) / f64::from(self.data_worlds);
                let range = margin * (ratio + 1.0).sqrt();
                Fitted {
                    metric: moment.metric.into(),
                    held_out: moment.held_out,
                    data: moment.value,
                    source: moment.source.clone(),
                    mean: means[k],
                    deviation,
                    range,
                    inside: (moment.value - means[k]).abs() <= range,
                }
            })
            .collect()
    }

    /// `x' y` for matrices stored by rows.
    fn cross(x: &[Vec<f64>], y: &[Vec<f64>]) -> Vec<Vec<f64>> {
        let (columns, width) = (x.first().map_or(0, Vec::len), y.first().map_or(0, Vec::len));
        (0..columns)
            .map(|i| (0..width).map(|j| x.iter().zip(y).map(|(a, b)| a[i] * b[j]).sum()).collect())
            .collect()
    }

    fn multiply(x: &[Vec<f64>], y: &[Vec<f64>]) -> Vec<Vec<f64>> {
        x.iter()
            .map(|row| {
                (0..y[0].len()).map(|j| row.iter().zip(y).map(|(a, b)| a * b[j]).sum()).collect()
            })
            .collect()
    }

    /// Gauss-Jordan elimination with partial pivoting. Nothing if a pivot vanishes against the
    /// largest diagonal entry.
    fn invert(matrix: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
        let n = matrix.len();
        let largest = (0..n).map(|i| matrix[i][i].abs()).fold(0.0, f64::max);
        let mut work: Vec<Vec<f64>> = matrix
            .iter()
            .enumerate()
            .map(|(i, row)| {
                row.iter().copied().chain((0..n).map(|j| f64::from(u8::from(i == j)))).collect()
            })
            .collect();
        for column in 0..n {
            let pivot = (column..n)
                .max_by(|&a, &b| work[a][column].abs().total_cmp(&work[b][column].abs()))?;
            let size = work[pivot][column].abs();
            if size.is_nan() || size <= Self::SINGULAR * largest {
                return None;
            }
            work.swap(column, pivot);
            let lead = work[column][column];
            work[column].iter_mut().for_each(|value| *value /= lead);
            let leading = work[column].clone();
            for (row, values) in work.iter_mut().enumerate() {
                let factor = values[column];
                if row != column && factor != 0.0 {
                    values
                        .iter_mut()
                        .zip(&leading)
                        .for_each(|(value, lead)| *value -= factor * lead);
                }
            }
        }
        Some(work.into_iter().map(|row| row[n..].to_vec()).collect())
    }
}

impl fmt::Display for Estimate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ran = self.evaluations.len();
        writeln!(
            f,
            "{}: {ran} candidates of {} worlds each, {} surviving at the estimate, objective {:.4}",
            self.name, self.worlds, self.survivors, self.objective
        )?;
        if let Some(truth) = self.truth_objective {
            writeln!(f, "objective at the truth on the same seeds {truth:.4}")?;
        }
        if self.stopped {
            writeln!(
                f,
                "the search stopped at its limit of {} candidates",
                Calibration::EVALUATIONS_MAX
            )?;
        }
        writeln!(
            f,
            "\n{:<22} {:>6} {:>6} {:>6} {:>9} {:>9}  identified",
            "parameter", "low", "high", "truth", "estimate", "error"
        )?;
        for p in &self.parameters {
            let truth = p.truth.map_or("-".into(), |truth| truth.to_string());
            let error = p.error.map_or("-".into(), |error| format!("{error:.2}"));
            let verdict =
                p.reason.as_deref().map_or("yes".into(), |reason| format!("no: {reason}"));
            let estimate = format!("{}{}", p.estimate, if p.edge { "*" } else { "" });
            writeln!(
                f,
                "{:<22} {:>6} {:>6} {truth:>6} {estimate:>9} {error:>9}  {verdict}",
                p.setting, p.low, p.high
            )?;
        }
        if self.parameters.iter().any(|p| p.edge) {
            writeln!(f, "* on the edge of its range, where its error does not apply")?;
        }
        writeln!(
            f,
            "\n{:<22} {:<8} {:>10} {:>10} {:>10}  inside",
            "moment", "role", "data", "model", "+/- 95%"
        )?;
        for m in &self.moments {
            let role = if m.held_out { "held out" } else { "target" };
            let inside = if m.inside { "yes" } else { "no" };
            writeln!(
                f,
                "{:<22} {role:<8} {:>10.5} {:>10.5} {:>10.5}  {inside}",
                m.metric, m.data, m.mean, m.range
            )?;
        }
        Ok(())
    }
}
