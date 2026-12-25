//! Runs the scenarios whose name contains the first argument.

use std::process::ExitCode;

use sugarscape_e2e::Scenarios;

fn main() -> ExitCode {
    Scenarios::run(&std::env::args().nth(1).unwrap_or_default())
}
