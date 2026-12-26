use numpy::{IntoPyArray as _, PyArray1, PyArray2, PyArrayMethods as _};
use pyo3::prelude::*;
use sugarscape_classics::{Board, Exchange, Market, Segregation};
use sugarscape_metrics::Metrics;

use crate::batch::refuse;

/// People who exchange money in random pairs.
#[pyclass(name = "Exchange", module = "sugarscape._native")]
#[derive(Debug)]
pub(crate) struct PyExchange(Exchange);

#[pymethods]
impl PyExchange {
    /// Found a market from its JSON.
    #[new]
    fn new(market: &str, seed: u64) -> PyResult<Self> {
        let market: Market = serde_json::from_str(market).map_err(refuse)?;
        Exchange::new(market, seed).map(Self).map_err(refuse)
    }

    /// Advance some ticks, looking for an interrupt now and then.
    fn advance(&mut self, py: Python<'_>, ticks: u32) -> PyResult<()> {
        for left in (0..ticks).rev() {
            py.detach(|| self.0.step());
            if left.is_multiple_of(64) {
                py.check_signals()?;
            }
        }
        Ok(())
    }

    /// Money by person.
    #[getter]
    fn money<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u64>> {
        self.0.money().to_vec().into_pyarray(py)
    }

    /// Money collected and not yet paid out.
    #[getter]
    fn pot(&self) -> u64 {
        self.0.pot()
    }

    /// Completed ticks.
    #[getter]
    fn tick(&self) -> u32 {
        self.0.tick()
    }
}

/// Schelling's checkerboard.
#[pyclass(name = "Segregation", module = "sugarscape._native")]
#[derive(Debug)]
pub(crate) struct PySegregation {
    town: Segregation,
    columns: usize,
}

#[pymethods]
impl PySegregation {
    /// Settle a board from its JSON.
    #[new]
    fn new(board: &str, seed: u64) -> PyResult<Self> {
        let board: Board = serde_json::from_str(board).map_err(refuse)?;
        let town = Segregation::new(board, seed).map_err(refuse)?;
        Ok(Self { town, columns: board.columns as usize })
    }

    /// Give everybody one turn. Gives the number of moves.
    fn step(&mut self, py: Python<'_>) -> PyResult<u32> {
        py.check_signals()?;
        Ok(py.detach(|| self.town.step()))
    }

    /// Color by row and column.
    #[getter]
    fn cells<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<u8>>> {
        let cells = self.town.cells().to_vec();
        let rows = cells.len() / self.columns;
        cells.into_pyarray(py).reshape([rows, self.columns])
    }

    /// Neighbors of the same and of the other color, by person.
    #[getter]
    fn neighbors<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<u32>>> {
        let counts: Vec<u32> = self.town.surroundings().flatten().collect();
        let people = counts.len() / 2;
        counts.into_pyarray(py).reshape([people, 2])
    }

    /// Completed ticks.
    #[getter]
    fn tick(&self) -> u32 {
        self.town.tick()
    }
}

/// Gini coefficient of whole numbers, in any order.
#[pyfunction]
pub(crate) fn gini(values: Vec<u64>) -> f64 {
    let mut values = values;
    values.sort_unstable();
    Metrics::gini_of(&values)
}
