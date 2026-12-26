use numpy::{IntoPyArray as _, PyArray1, PyArray2, PyArrayMethods as _};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use sugarscape_metrics::{Indices, Latin, Morris, Point, Sobol};

fn refuse(error: String) -> PyErr {
    PyValueError::new_err(error)
}

/// Points as rows of a matrix with a column per factor.
fn matrix(py: Python<'_>, points: Vec<Point>, factors: u32) -> PyResult<Bound<'_, PyArray2<f64>>> {
    let rows = points.len();
    let flat: Vec<f64> = points.into_iter().flatten().collect();
    flat.into_pyarray(py).reshape([rows, factors as usize])
}

/// A Latin hypercube of points in the unit cube.
#[pyfunction]
pub(crate) fn latin(
    py: Python<'_>,
    factors: u32,
    points: u32,
    seed: u64,
) -> PyResult<Bound<'_, PyArray2<f64>>> {
    let design = Latin { factors, points };
    matrix(py, design.sample(seed).map_err(refuse)?, factors)
}

/// The trajectories of Morris screening, point by point.
#[pyfunction]
pub(crate) fn morris(
    py: Python<'_>,
    factors: u32,
    trajectories: u32,
    levels: u32,
    seed: u64,
) -> PyResult<Bound<'_, PyArray2<f64>>> {
    let design = Morris { factors, trajectories, levels };
    matrix(py, design.sample(seed).map_err(refuse)?, factors)
}

/// Mean, mean absolute, and deviation of every factor's elementary effects, from the points
/// that were run and their outputs.
#[pyfunction]
pub(crate) fn screen(
    factors: u32,
    trajectories: u32,
    levels: u32,
    points: &Bound<'_, PyArray2<f64>>,
    outputs: &Bound<'_, PyArray1<f64>>,
) -> PyResult<Vec<(f64, f64, f64)>> {
    let design = Morris { factors, trajectories, levels };
    let points: Vec<Point> =
        points.readonly().as_array().rows().into_iter().map(|row| row.to_vec()).collect();
    let outputs = outputs.readonly().as_array().to_vec();
    let screened = design.analyze(&points, &outputs).map_err(refuse)?;
    Ok(screened.iter().map(|factor| (factor.mean, factor.absolute, factor.deviation)).collect())
}

/// The points of a Sobol design: `A`, `B`, then each `AB_i`.
#[pyfunction]
pub(crate) fn sobol(
    py: Python<'_>,
    factors: u32,
    samples: u32,
    seed: u64,
) -> PyResult<Bound<'_, PyArray2<f64>>> {
    let design = Sobol { factors, samples };
    matrix(py, design.sample(seed).map_err(refuse)?, factors)
}

/// First-order and total indices of every factor, each as estimate, low, and high.
#[pyfunction]
pub(crate) fn indices(
    factors: u32,
    samples: u32,
    outputs: &Bound<'_, PyArray1<f64>>,
    resamples: u32,
    seed: u64,
) -> PyResult<Vec<[f64; 6]>> {
    let design = Sobol { factors, samples };
    let outputs = outputs.readonly().as_array().to_vec();
    let estimated = design.analyze(&outputs, resamples, seed).map_err(refuse)?;
    Ok(estimated
        .iter()
        .map(|Indices { first, total }| {
            [first.estimate, first.low, first.high, total.estimate, total.low, total.high]
        })
        .collect())
}
