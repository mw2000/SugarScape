use std::num::NonZeroUsize;

use numpy::{IntoPyArray as _, PyArray1, PyArray2, PyArray3, PyArrayMethods as _};
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use serde::Deserialize;
use sugarscape_engine::{Action, Config, Government, Simulation};
use sugarscape_learning::{Batch, Layout, Reward};
use sugarscape_view::Frame;

/// Worlds with the same rules and different seeds, played together.
#[pyclass(subclass, name = "Batch", module = "sugarscape._native")]
#[derive(Debug)]
pub(crate) struct PyBatch(Batch);

/// The observation table and the mask of open paths.
type Seen<'py> = (Bound<'py, PyArray2<f32>>, Bound<'py, PyArray2<bool>>);
/// Rewards, and who is still alive.
type Brought<'py> = (Bound<'py, PyArray1<f32>>, Bound<'py, PyArray1<bool>>);

pub(crate) fn refuse(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> PyErr {
    PyValueError::new_err(error.into().to_string())
}

/// How to play the worlds, written as JSON by the package.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Options {
    seeds: Vec<u64>,
    reach: Option<u32>,
    blocks: Vec<Block>,
    reward: Reward,
    focus: Option<u32>,
    workers: NonZeroUsize,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Block {
    Own,
    Sight,
    Public,
}

impl PyBatch {
    fn check(&self, world: usize) -> PyResult<()> {
        let is_known = world < self.0.len();
        is_known.then_some(()).ok_or_else(|| PyIndexError::new_err("there is no such world"))
    }
}

#[pymethods]
impl PyBatch {
    /// Found the worlds from the JSON of a configuration and of the options.
    #[new]
    fn new(py: Python<'_>, config: &str, options: &str) -> PyResult<Self> {
        let config: Config = serde_json::from_str(config).map_err(refuse)?;
        let options: Options = serde_json::from_str(options).map_err(refuse)?;
        config.validate().map_err(refuse)?;
        let reach = options.reach.unwrap_or(config.vision[1]);
        if !(1..=Config::VISION_MAX).contains(&reach) {
            return Err(refuse("reach out of range"));
        }
        let shows = |block| options.blocks.contains(&block);
        let layout = Layout {
            reach,
            own: shows(Block::Own),
            sight: shows(Block::Sight),
            public: shows(Block::Public),
        };
        let Options { seeds, reward, focus, workers, .. } = &options;
        py.detach(|| Batch::new(config, seeds, layout, *reward, *focus, *workers))
            .map(Self)
            .map_err(refuse)
    }

    fn __len__(&self) -> usize {
        self.0.len()
    }

    /// Number of columns of an observation.
    #[getter]
    fn width(&self) -> usize {
        self.0.layout().width()
    }

    /// Number of paths an agent chooses from, including home.
    #[getter]
    fn paths(&self) -> usize {
        self.0.layout().paths()
    }

    /// Completed ticks of a world.
    fn tick(&self, world: usize) -> PyResult<u32> {
        self.check(world)?;
        Ok(self.0.simulation(world).tick())
    }

    /// Number of living agents in a world.
    fn population(&self, world: usize) -> PyResult<usize> {
        self.check(world)?;
        Ok(self.0.simulation(world).agents().len())
    }

    /// First row of every world, then the number of rows.
    fn offsets<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray1<i64>>> {
        let rows = self.0.offsets().into_iter().map(i64::try_from).collect::<Result<Vec<_>, _>>();
        Ok(rows.map_err(refuse)?.into_pyarray(py))
    }

    /// Identity of the agent in every row.
    fn identities<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u32>> {
        self.0.identities().into_pyarray(py)
    }

    /// One row of observations, and one of open paths, per acting agent.
    fn observe<'py>(&mut self, py: Python<'py>) -> PyResult<Seen<'py>> {
        let (columns, mask) = py.detach(|| self.0.observe());
        let rows = mask.len() / self.paths();
        let columns = columns.into_pyarray(py).reshape([rows, self.width()])?;
        Ok((columns, mask.into_pyarray(py).reshape([rows, self.paths()])?))
    }

    /// Advance one tick. A path of -1, a thrift of 0, and a markup of 0 are the built-in rule's.
    #[pyo3(signature = (paths, thrifts=None, markups=None))]
    fn step<'py>(
        &mut self,
        py: Python<'py>,
        paths: &Bound<'py, PyArray1<i64>>,
        thrifts: Option<&Bound<'py, PyArray1<i64>>>,
        markups: Option<&Bound<'py, PyArray1<i64>>>,
    ) -> PyResult<Brought<'py>> {
        let paths = paths.readonly();
        let mut actions = Vec::with_capacity(paths.len()?);
        for &path in paths.as_array() {
            let path = if path == -1 { None } else { Some(u32::try_from(path).map_err(refuse)?) };
            actions.push(Action { path, ..Action::default() });
        }
        if let Some(thrifts) = thrifts {
            fill(&mut actions, thrifts, |action| &mut action.thrift)?;
        }
        if let Some(markups) = markups {
            fill(&mut actions, markups, |action| &mut action.markup)?;
        }
        let outcome = py.detach(|| self.0.step(&actions)).map_err(refuse)?;
        Ok((outcome.rewards.into_pyarray(py), outcome.alive.into_pyarray(py)))
    }

    /// Run every world for some ticks under the built-in rule.
    fn advance(&mut self, py: Python<'_>, ticks: u32) -> PyResult<()> {
        py.detach(|| self.0.advance(ticks)).map_err(refuse)
    }

    /// Change a government's policy, given as JSON.
    fn enact(&mut self, world: usize, policy: &str) -> PyResult<()> {
        self.check(world)?;
        let policy: Government = serde_json::from_str(policy).map_err(refuse)?;
        self.0.enact(world, policy).map_err(refuse)
    }

    /// `INDICATORS` of every world.
    fn indicators<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<f64>>> {
        let rows = py.detach(|| self.0.indicators());
        table(py, &rows)
    }

    /// `OBJECTIVES` of every world.
    fn objectives<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<f64>>> {
        let rows = py.detach(|| self.0.objectives());
        table(py, &rows)
    }

    /// Found a world again from another seed, with the original policy.
    fn reset(&mut self, world: usize, seed: u64) -> PyResult<()> {
        self.check(world)?;
        self.0.reset(world, seed).map_err(refuse)
    }

    /// Canonical bytes of a world's state, as the command line writes them.
    fn snapshot<'py>(&self, py: Python<'py>, world: usize) -> PyResult<Bound<'py, PyBytes>> {
        self.check(world)?;
        Ok(PyBytes::new(py, &self.0.simulation(world).snapshot()))
    }

    /// Continue a world from a snapshot.
    fn load(&mut self, world: usize, snapshot: &[u8]) -> PyResult<()> {
        self.check(world)?;
        self.0.load(world, Simulation::restore(snapshot).map_err(refuse)?).map_err(refuse)
    }

    /// Hash of a world's state.
    fn fingerprint(&self, world: usize) -> PyResult<String> {
        self.check(world)?;
        Ok(self.0.simulation(world).fingerprint())
    }

    /// A world's configuration and the policy now in force, as JSON.
    fn config(&self, world: usize) -> PyResult<String> {
        self.check(world)?;
        serde_json::to_string(self.0.simulation(world).config()).map_err(refuse)
    }

    /// A picture of a world with `scale` pixels per cell: rows, columns, then red, green, and
    /// blue. The agent with the identity `focus` is red.
    #[pyo3(signature = (world, scale=8, focus=None))]
    fn frame<'py>(
        &self,
        py: Python<'py>,
        world: usize,
        scale: u32,
        focus: Option<u32>,
    ) -> PyResult<Bound<'py, PyArray3<u8>>> {
        self.check(world)?;
        if !(1..=Frame::SCALE_MAX).contains(&scale) {
            return Err(refuse("scale out of range"));
        }
        let frame = Frame::paint(self.0.simulation(world), scale, focus);
        let shape = [frame.height as usize, frame.width as usize, 3];
        frame.pixels.into_pyarray(py).reshape(shape)
    }
}

fn table<'py, const N: usize>(
    py: Python<'py>,
    rows: &[[f64; N]],
) -> PyResult<Bound<'py, PyArray2<f64>>> {
    rows.as_flattened().to_vec().into_pyarray(py).reshape([rows.len(), N])
}

/// Set one term of trade in every action. Zero leaves it open.
fn fill(
    actions: &mut [Action],
    values: &Bound<'_, PyArray1<i64>>,
    term: impl Fn(&mut Action) -> &mut Option<u32>,
) -> PyResult<()> {
    let values = values.readonly();
    if values.len()? != actions.len() {
        return Err(refuse("give one value per path"));
    }
    for (action, &value) in actions.iter_mut().zip(values.as_array()) {
        let value = u32::try_from(value).map_err(refuse)?;
        *term(action) = (value > 0).then_some(value);
    }
    Ok(())
}
