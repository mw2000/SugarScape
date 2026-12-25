//! Simulates a consecutive range of seeds.

use std::process::ExitCode;

use sugarscape_dst::{Harness, Scenario};

fn main() -> ExitCode {
    Harness::launch(env!("CARGO_PKG_NAME"), Scenario::run)
}
