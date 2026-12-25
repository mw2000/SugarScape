#![doc = include_str!("../README.md")]

mod config;
pub use config::{Config, Landscape};

mod draws;

mod error;
pub use error::Error;

mod model;
pub use model::{Agent, Flows};

mod simulation;
pub use simulation::Simulation;

mod snapshot;

mod terrain;
