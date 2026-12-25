#![doc = include_str!("../README.md")]

mod measure;
pub use measure::Metrics;

mod output;

mod paired;
pub use paired::Paired;
