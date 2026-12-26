#![doc = include_str!("../README.md")]

mod benchmark;

mod calibration;
pub use calibration::{Calibration, Effect, Estimate, Estimated, Evaluation, Fitted};

mod classic;

mod command;
pub use command::Runner;

mod comparison;

mod course;

mod experiment;
pub use experiment::{Arm, Experiment, Shock, Timed};

mod fork;

mod manifest;
pub use manifest::{Checkpoint, Manifest, Run};

mod record;

mod sample;

mod study;

mod suite;

mod telemetry;

mod threads;
pub use threads::Threads;

/// Failures at the IO boundary, reported to a person.
pub type Error = Box<dyn std::error::Error + Send + Sync>;
