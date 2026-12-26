#![doc = include_str!("../README.md")]

mod measure;
pub use measure::Metrics;

mod output;
pub use output::Values;

mod paired;
pub use paired::Paired;

mod sensitivity;
pub use sensitivity::{
    FACTORS_MAX, Indices, Interval, Latin, Morris, POINTS_MAX, Point, Screening, Sobol,
};
