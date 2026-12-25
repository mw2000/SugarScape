//! Fuzzes a consecutive range of seeds.

use std::process::ExitCode;

use sugarscape_dst::Harness;
use sugarscape_fuzz::Targets;

fn main() -> ExitCode {
    Harness::launch(env!("CARGO_PKG_NAME"), Targets::run)
}
