use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use numpy::{IntoPyArray as _, PyArray1, PyArray3, PyArrayMethods as _};
use pyo3::exceptions::{PyKeyError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use sugarscape_engine::{
    Agent, Alone, Config, Credit, Firm, Government, Industry, Intervention, Market, Simulation,
};
use sugarscape_experiments::{Calibration, Experiment, Threads};
use sugarscape_metrics::{Metrics, Paired, Values};

use crate::batch::refuse;

/// One economy, and what has been observed of it.
#[pyclass(name = "Economy", module = "sugarscape._native")]
#[derive(Debug)]
pub(crate) struct PyEconomy {
    simulation: Simulation,
    rows: Vec<Metrics>,
    /// How the world came to be, unless it was restored from a snapshot.
    past: Option<Past>,
}

/// A world's founding settings, and every shock and intervention by the completed ticks after
/// which it came.
#[derive(Clone, Debug)]
struct Past {
    founding: Config,
    shocks: Vec<(u32, u32)>,
    interventions: Vec<(u32, Intervention)>,
}

impl PyEconomy {
    /// Time between looks for an interrupt from the keyboard.
    const PATIENCE: Duration = Duration::from_millis(100);

    fn column<T: numpy::Element>(
        &self,
        table: &Bound<'_, PyDict>,
        name: &str,
        read: impl Fn(&Agent) -> T,
    ) -> PyResult<()> {
        let values: Vec<T> = self.simulation.agents().iter().map(read).collect();
        table.set_item(name, values.into_pyarray(table.py()))
    }

    /// Goods by rows of the map.
    fn map<'py>(
        &self,
        py: Python<'py>,
        layers: &[Vec<u32>; 2],
    ) -> PyResult<Bound<'py, PyArray3<u32>>> {
        let config = self.simulation.config();
        let layers: Vec<u32> = layers.iter().flatten().copied().collect();
        let (height, width) = (config.height as usize, config.width as usize);
        let goods = layers.len() / (height * width);
        layers.into_pyarray(py).reshape([goods, height, width])
    }
}

#[pymethods]
impl PyEconomy {
    /// Found an economy from the JSON of a configuration.
    #[new]
    fn new(py: Python<'_>, config: &str) -> PyResult<Self> {
        let config: Config = serde_json::from_str(config).map_err(|error| misread(&error))?;
        let founding = config.clone();
        let simulation = py.detach(|| Simulation::new(config)).map_err(refuse)?;
        let past = Past { founding, shocks: Vec::new(), interventions: Vec::new() };
        Ok(Self { simulation, rows: Vec::new(), past: Some(past) })
    }

    /// Advance some ticks, and observe every so many of them and the last. A shock hits the first.
    fn advance(
        &mut self,
        py: Python<'_>,
        ticks: u32,
        shock: u32,
        every: u32,
        threads: NonZeroUsize,
    ) -> PyResult<()> {
        if every == 0 {
            return Err(refuse("observe every 1 or more ticks"));
        }
        let end = self.simulation.tick().checked_add(ticks);
        let end = end.ok_or_else(|| refuse("too many ticks"))?;
        if let Some(past) = self.past.as_mut().filter(|_| shock > 0 && ticks > 0) {
            past.shocks.push((self.simulation.tick(), shock));
        }
        let mut shock = shock;
        while self.simulation.tick() < end {
            py.detach(|| {
                let started = Instant::now();
                while self.simulation.tick() < end && started.elapsed() < Self::PATIENCE {
                    let destroyed = std::mem::take(&mut shock);
                    let flows = if threads.get() == 1 {
                        self.simulation.act(destroyed, &[], &Alone)?
                    } else {
                        self.simulation.act(destroyed, &[], &Threads(threads))?
                    };
                    let tick = self.simulation.tick();
                    if tick == end || tick.is_multiple_of(every) {
                        self.rows.push(Metrics::observe(&self.simulation, &flows));
                    }
                }
                Ok(())
            })
            .map_err(|error: sugarscape_engine::Error| refuse(error))?;
            py.check_signals()?;
        }
        Ok(())
    }

    /// Names of the metrics that this world gives a meaning.
    fn meaningful(&self) -> Vec<&'static str> {
        Metrics::meaningful(self.simulation.config())
    }

    /// Observations so far, as named arrays.
    fn observations<'py>(
        &self,
        py: Python<'py>,
        names: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyDict>> {
        columns(py, &names.extract::<Vec<_>>()?, &self.rows)
    }

    /// Living agents by identity, as named arrays.
    fn people<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let table = PyDict::new(py);
        let (width, tick) = (self.simulation.config().width, self.simulation.tick());
        let parent = |agent: &Agent, which: usize| {
            agent.origin.map_or(-1, |origin| i64::from(origin.parents[which]))
        };
        self.column(&table, "id", |agent| agent.id)?;
        self.column(&table, "x", |agent| agent.position % width)?;
        self.column(&table, "y", |agent| agent.position / width)?;
        self.column(&table, "age", |agent| agent.age(tick))?;
        self.column(&table, "lifespan", |agent| agent.lifespan)?;
        self.column(&table, "vision", |agent| agent.vision)?;
        self.column(&table, "sugar_metabolism", |agent| agent.metabolism[0])?;
        self.column(&table, "spice_metabolism", |agent| agent.metabolism[1])?;
        self.column(&table, "sugar", |agent| agent.wealth[0])?;
        self.column(&table, "spice", |agent| agent.wealth[1])?;
        self.column(&table, "cash", |agent| agent.cash)?;
        self.column(&table, "deposit", |agent| agent.deposit)?;
        self.column(&table, "income", |agent| agent.income)?;
        self.column(&table, "first_parent", |agent| parent(agent, 0))?;
        self.column(&table, "second_parent", |agent| parent(agent, 1))?;
        Ok(table)
    }

    /// Open firms by number, as named arrays.
    fn companies<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let goods = if self.simulation.config().spice.is_some() { 2 } else { 1 };
        // A closed firm has no capital.
        let firms: Vec<_> =
            (0_u32..).zip(self.simulation.firms()).filter(|(_, firm)| firm.capital > 0).collect();
        let table = PyDict::new(py);
        let numbers = |read: fn(&Firm) -> u64| {
            firms.iter().map(|(_, firm)| read(firm)).collect::<Vec<_>>().into_pyarray(py)
        };
        let ids: Vec<u32> = firms.iter().map(|(number, _)| *number).collect();
        let made: Vec<&str> =
            ids.iter().map(|number| ["sugar", "spice"][*number as usize % goods]).collect();
        let owners: Vec<i64> =
            firms.iter().map(|(_, firm)| firm.owner.map_or(-1, i64::from)).collect();
        table.set_item("id", ids.into_pyarray(py))?;
        table.set_item("good", made)?;
        table.set_item("owner", owners.into_pyarray(py))?;
        table.set_item("cash", numbers(|firm| firm.cash))?;
        table.set_item("stock", numbers(|firm| firm.stock))?;
        table.set_item("materials", numbers(|firm| firm.materials))?;
        table.set_item("capital", numbers(|firm| firm.capital))?;
        table.set_item("debt", numbers(|firm| firm.debt))?;
        table.set_item("ask", numbers(|firm| firm.ask))?;
        Ok(table)
    }

    /// Units on every cell now: goods, then rows, then columns.
    #[getter]
    fn land<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray3<u32>>> {
        self.map(py, self.simulation.land())
    }

    /// Most units every cell can hold, in the arrangement of `land`.
    #[getter]
    fn capacity<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray3<u32>>> {
        self.map(py, self.simulation.capacities())
    }

    /// Completed ticks.
    #[getter]
    fn tick(&self) -> u32 {
        self.simulation.tick()
    }

    /// Number of living agents.
    #[getter]
    fn population(&self) -> usize {
        self.simulation.agents().len()
    }

    /// Money of the government.
    #[getter]
    fn treasury(&self) -> u64 {
        self.simulation.treasury()
    }

    /// The bank's own money, and the losses it has not covered.
    #[getter]
    fn bank(&self) -> (u64, u64) {
        let bank = self.simulation.bank();
        (bank.vault, bank.deficit)
    }

    /// Hash of the state. Equal states, and only those, share it.
    #[getter]
    fn fingerprint(&self) -> String {
        self.simulation.fingerprint()
    }

    /// Change the running world, given as the JSON of an intervention.
    fn intervene(&mut self, intervention: &str) -> PyResult<()> {
        let intervention: Intervention =
            serde_json::from_str(intervention).map_err(|error| misread(&error))?;
        self.simulation.intervene(&intervention).map_err(refuse)?;
        if let Some(past) = &mut self.past {
            past.interventions.push((self.simulation.tick(), intervention));
        }
        Ok(())
    }

    /// Found the world again and live through the same shocks and interventions up to now, with
    /// no history.
    fn replay(&self, py: Python<'_>) -> PyResult<Self> {
        let past = self.past.clone().ok_or_else(|| {
            refuse("a restored economy does not know its past; replay the one it came from")
        })?;
        let end = self.simulation.tick();
        let simulation = py
            .detach(|| {
                let mut simulation = Simulation::new(past.founding.clone())?;
                while simulation.tick() < end {
                    let tick = simulation.tick();
                    for (_, change) in past.interventions.iter().filter(|(at, _)| *at == tick) {
                        simulation.intervene(change)?;
                    }
                    let shock = past.shocks.iter().find(|(at, _)| *at == tick);
                    simulation.step(shock.map_or(0, |(_, amount)| *amount))?;
                }
                // Changes made since the last tick come before the next one.
                for (_, change) in past.interventions.iter().filter(|(at, _)| *at == end) {
                    simulation.intervene(change)?;
                }
                Ok(simulation)
            })
            .map_err(|error: sugarscape_engine::Error| refuse(error))?;
        Ok(Self { simulation, rows: Vec::new(), past: Some(past) })
    }

    /// Every shock and intervention so far, as JSON, or nothing for a restored economy.
    fn course(&self) -> PyResult<Option<String>> {
        let Some(past) = &self.past else { return Ok(None) };
        let shocks: Vec<_> = past
            .shocks
            .iter()
            .map(|(tick, amount)| serde_json::json!({ "tick": tick, "amount": amount }))
            .collect();
        let interventions: Vec<_> = past
            .interventions
            .iter()
            .map(|(tick, change)| serde_json::json!({ "tick": tick, "intervention": change }))
            .collect();
        let course = serde_json::json!({ "shocks": shocks, "interventions": interventions });
        serde_json::to_string(&course).map(Some).map_err(refuse)
    }

    /// An independent copy, with its history.
    fn copy(&self, py: Python<'_>) -> Self {
        py.detach(|| Self {
            simulation: self.simulation.clone(),
            rows: self.rows.clone(),
            past: self.past.clone(),
        })
    }

    /// Canonical bytes of the state, as the command line writes them. Leaves out the history.
    fn snapshot<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.simulation.snapshot())
    }

    /// Continue from a snapshot, with no history.
    #[staticmethod]
    fn restore(snapshot: &[u8]) -> PyResult<Self> {
        let simulation = Simulation::restore(snapshot).map_err(refuse)?;
        Ok(Self { simulation, rows: Vec::new(), past: None })
    }

    /// The configuration and the policy now in force, as JSON.
    fn describe(&self) -> PyResult<String> {
        serde_json::to_string(self.simulation.config()).map_err(refuse)
    }
}

/// Say what is wrong with a setting. Its place in the JSON that the package wrote helps nobody.
fn misread(error: &serde_json::Error) -> PyErr {
    let message = error.to_string();
    refuse(message.split(" at line ").next().unwrap_or(&message))
}

fn columns<'py>(
    py: Python<'py>,
    names: &[String],
    rows: &[Metrics],
) -> PyResult<Bound<'py, PyDict>> {
    let table = PyDict::new(py);
    for name in names {
        match Metrics::column(name, rows) {
            Some(Values::Counts(values)) => table.set_item(name, values.into_pyarray(py))?,
            Some(Values::Reals(values)) => table.set_item(name, values.into_pyarray(py))?,
            None => return Err(PyKeyError::new_err(format!("there is no metric {name:?}"))),
        }
    }
    Ok(table)
}

/// Run an experiment, given as the JSON of an experiment file. Gives the names of the arms, the
/// arm and seed of every row, and the columns.
#[pyfunction]
pub(crate) fn sample<'py>(
    py: Python<'py>,
    design: &str,
    names: &Bound<'py, PyAny>,
    every: u32,
    workers: usize,
) -> PyResult<(Vec<String>, Bound<'py, PyDict>)> {
    let names: Vec<String> = names.extract()?;
    // Refuse a wrong name before the work, not after it.
    columns(py, &names, &[])?;
    let experiment = Experiment::parse_json(design).map_err(refuse)?;
    let result = interruptible(py, |stop| experiment.sample(workers, every, stop))?;
    let (mut arms, mut seeds, mut rows) = (Vec::new(), Vec::new(), Vec::new());
    for index in 0..experiment.arms.len() {
        for (seed, worlds) in (experiment.seed..).zip(&result) {
            let world = &worlds[index];
            arms.resize(arms.len() + world.len(), u32::try_from(index).map_err(refuse)?);
            seeds.resize(seeds.len() + world.len(), seed);
            rows.extend_from_slice(world);
        }
    }
    drop(result);
    let table = PyDict::new(py);
    table.set_item("arm", arms.into_pyarray(py))?;
    table.set_item("seed", seeds.into_pyarray(py))?;
    table.update(columns(py, &names, &rows)?.as_mapping())?;
    Ok((experiment.arms.into_iter().map(|arm| arm.name).collect(), table))
}

/// Do some work on another thread, and stop it when Python is interrupted.
fn interruptible<T: Send>(
    py: Python<'_>,
    work: impl FnOnce(&AtomicBool) -> Result<T, sugarscape_experiments::Error> + Send,
) -> PyResult<T> {
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let run = scope.spawn(|| work(&stop));
        let mut interrupt = Ok(());
        while !run.is_finished() && interrupt.is_ok() {
            py.detach(|| std::thread::sleep(Duration::from_millis(20)));
            interrupt = py.check_signals();
        }
        stop.store(interrupt.is_err(), Ordering::Relaxed);
        let result = py.detach(|| run.join().expect("the engine does not panic"));
        interrupt.and(result.map_err(refuse))
    })
}

/// Run a calibration file, and give what it found as JSON.
#[pyfunction]
pub(crate) fn calibrate(py: Python<'_>, path: &str, workers: usize) -> PyResult<String> {
    let file = Path::new(path);
    let text = std::fs::read_to_string(file).map_err(|error| refuse(format!("{path}: {error}")))?;
    let directory = file.parent().unwrap_or(Path::new("."));
    let calibration =
        Calibration::parse(&text, directory).map_err(|error| refuse(format!("{path}: {error}")))?;
    let estimate = interruptible(py, |stop| calibration.estimate(workers, stop))?;
    serde_json::to_string(&estimate).map_err(refuse)
}

/// Names of the metrics that any arm of an experiment, given as JSON, gives a meaning.
#[pyfunction]
pub(crate) fn meaningful(design: &str) -> PyResult<Vec<&'static str>> {
    let experiment = Experiment::parse_json(design).map_err(refuse)?;
    let each: Vec<_> = experiment.arms.iter().map(|arm| Metrics::meaningful(&arm.config)).collect();
    let any = |name: &&str| each.iter().any(|names| names.contains(name));
    Ok(Metrics::names().into_iter().filter(any).collect())
}

/// Mean, half the width of its 95% Student t interval, and the two-sided p-value of a zero mean,
/// for independent values. Nothing for fewer than two.
#[pyfunction]
pub(crate) fn estimate(values: &Bound<'_, PyArray1<f64>>) -> Option<(f64, f64, f64)> {
    let values = values.readonly().as_array().to_vec();
    Paired::estimate(&values).map(|estimate| (estimate.mean, estimate.margin, estimate.p))
}

/// The settings a world has when none are given, as JSON.
#[pyfunction]
pub(crate) fn defaults() -> PyResult<String> {
    let parts = serde_json::json!({
        "world": Config::default(),
        "market": Market::default(),
        "government": Government::default(),
        "industry": Industry::default(),
        "credit": Credit::default(),
    });
    serde_json::to_string(&parts).map_err(|error| PyValueError::new_err(error.to_string()))
}

/// Holm's adjustment of p-values from one family of tests, in their order.
#[pyfunction]
pub(crate) fn holm(p: &Bound<'_, PyArray1<f64>>) -> Vec<f64> {
    Paired::holm(&p.readonly().as_array().to_vec())
}
