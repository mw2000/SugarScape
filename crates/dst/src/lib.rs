#![doc = include_str!("../README.md")]

mod harness;
pub use harness::{Case, Harness, Random};

mod oracle;
pub use oracle::Oracle;

mod scenario;
pub use scenario::Scenario;
