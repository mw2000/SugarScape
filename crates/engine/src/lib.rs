#![doc = include_str!("../README.md")]

mod barter;

mod config;
pub use config::{Config, Landscape};

mod draws;
pub use draws::Purpose;

mod error;
pub use error::Error;

mod family;

mod model;
pub use model::{Agent, Basket, Flows, Origin};

mod simulation;
pub use simulation::Simulation;

mod snapshot;

mod terrain;
