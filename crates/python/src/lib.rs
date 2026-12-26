#![doc = include_str!("../README.md")]

mod batch;

mod classic;

mod economy;

mod sensitivity;

use pyo3::prelude::*;

/// Native half of the `sugarscape` package.
#[pymodule]
mod _native {
    use pyo3::exceptions::PyRuntimeError;
    use pyo3::prelude::*;
    use sugarscape_engine::Simulation;
    use sugarscape_learning::Social;
    use sugarscape_metrics::Metrics;
    use tracing_subscriber::filter::LevelFilter;
    use tracing_subscriber::fmt::format::FmtSpan;
    use tracing_subscriber::layer::SubscriberExt as _;
    use tracing_subscriber::util::SubscriberInitExt as _;
    use tracing_subscriber::{EnvFilter, fmt};

    #[pymodule_export]
    use crate::batch::PyBatch;
    #[pymodule_export]
    use crate::classic::{PyExchange, PySegregation, PySugarscape, gini};
    #[pymodule_export]
    use crate::economy::{PyEconomy, calibrate, defaults, estimate, holm, meaningful, sample};
    #[pymodule_export]
    use crate::sensitivity::{indices, latin, morris, screen, sobol};

    /// Write closed spans and events to stderr as JSON lines, filtered by `RUST_LOG`.
    #[pyfunction]
    fn trace() -> PyResult<()> {
        let filter = EnvFilter::builder().with_default_directive(LevelFilter::INFO.into());
        let json =
            fmt::layer().json().with_writer(std::io::stderr).with_span_events(FmtSpan::CLOSE);
        let subscriber = tracing_subscriber::registry().with(filter.from_env_lossy()).with(json);
        subscriber.try_init().map_err(|error| PyRuntimeError::new_err(error.to_string()))
    }

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("MODEL_VERSION", Simulation::VERSION)?;
        module.add("METRICS", Metrics::names())?;
        module.add("INDICATORS", Social::INDICATORS.to_vec())?;
        module.add("OBJECTIVES", Social::OBJECTIVES.to_vec())
    }
}
