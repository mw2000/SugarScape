//! Simulates a consecutive range of seeds.

use std::process::ExitCode;

use sugarscape_dst::{Classic, Harness, Rollout, Scenario, Sensitivity};

fn main() -> ExitCode {
    Harness::launch(env!("CARGO_PKG_NAME"), |case, random| {
        Scenario::run(case, random);
        Rollout::run(case, random);
        Classic::run(case, random);
        Sensitivity::run(case, random);
    })
}
