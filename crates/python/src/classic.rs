use numpy::{IntoPyArray as _, PyArray1, PyArray2, PyArrayMethods as _};
use pyo3::prelude::*;
use sugarscape_classics::{Board, Colony, Exchange, Fate, Market, Segregation, Sugarscape};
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

/// The sugarscape of Epstein and Axtell's Chapter II.
#[pyclass(name = "Sugarscape", module = "sugarscape._native")]
#[derive(Debug)]
pub(crate) struct PySugarscape(Sugarscape);

#[pymethods]
impl PySugarscape {
    /// Found a colony from its JSON.
    #[new]
    fn new(colony: &str, seed: u64) -> PyResult<Self> {
        let colony: Colony = serde_json::from_str(colony).map_err(refuse)?;
        Sugarscape::new(colony, seed).map(Self).map_err(refuse)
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

    /// The living, one column each for cell, vision, metabolism, age, and lifespan, which is zero
    /// for those who live until they starve.
    #[getter]
    fn foragers<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<u32>>> {
        let foragers = self.0.foragers();
        let traits = foragers.iter().flat_map(|forager| {
            let lifespan = forager.lifespan.unwrap_or(0);
            [forager.cell, forager.vision, forager.metabolism, forager.age, lifespan]
        });
        traits.collect::<Vec<_>>().into_pyarray(py).reshape([foragers.len(), 5])
    }

    /// Sugar held by each of the living.
    #[getter]
    fn wealth<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<u64>> {
        let sugar = self.0.foragers().iter().map(|forager| forager.sugar);
        sugar.collect::<Vec<_>>().into_pyarray(py)
    }

    /// Moves of the last tick in their order, one column each for forager, cell before, cell
    /// after, harvest, and fate: 0 lives, 1 starves, 2 dies of age.
    #[getter]
    fn turns<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<u32>>> {
        let turns = self.0.turns();
        let rows = turns.iter().flat_map(|turn| {
            let fate = match turn.fate {
                Fate::Lives => 0,
                Fate::Starves => 1,
                Fate::Ages => 2,
            };
            [turn.forager, turn.from, turn.to, turn.harvest, fate]
        });
        rows.collect::<Vec<_>>().into_pyarray(py).reshape([turns.len(), 5])
    }

    /// Sugar on each cell, by row from the north and column.
    #[getter]
    fn land<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<u8>>> {
        let side = Sugarscape::SIDE as usize;
        self.0.sugar().to_vec().into_pyarray(py).reshape([side, side])
    }

    /// Capacity of each cell, by row from the north and column. Approximates the book's Figure II-1.
    #[staticmethod]
    fn capacity(py: Python<'_>) -> PyResult<Bound<'_, PyArray2<u8>>> {
        let side = Sugarscape::SIDE as usize;
        Sugarscape::capacity().to_vec().into_pyarray(py).reshape([side, side])
    }

    /// Completed ticks.
    #[getter]
    fn tick(&self) -> u32 {
        self.0.tick()
    }
}

/// Gini coefficient of whole numbers, in any order.
#[pyfunction]
pub(crate) fn gini(values: Vec<u64>) -> f64 {
    let mut values = values;
    values.sort_unstable();
    Metrics::gini_of(&values)
}
