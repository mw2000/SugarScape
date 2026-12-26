use std::io::Write as _;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use serde_json::json;
use sugarscape_engine::{Flows, Simulation};
use sugarscape_metrics::Metrics;

use crate::benchmark::{Benchmark, Workload};
use crate::classic::Classic;
use crate::comparison::Comparison;
use crate::fork::Fork;
use crate::record::Record;
use crate::study::Study;
use crate::suite::Suite;
use crate::telemetry::Telemetry;
use crate::{Calibration, Error, Experiment, Manifest};

const USAGE: &str = "usage:
  sugarscape run EXPERIMENT.toml [--out DIR] [--jobs N]     run its [[arms]]
  sugarscape sweep EXPERIMENT.toml [--out DIR] [--jobs N]   run every [sweep] combination
  sugarscape compare CONTROL_ARM_DIR TREATED_ARM_DIR        paired differences
  sugarscape replay ARM_DIR                                 rerun and verify fingerprints
  sugarscape validate STUDY_DIR                             check a study's files, without
                                                            simulating
  sugarscape reproduce STUDY_DIR [--jobs N]                 validate, run again, and require
                                                            the same files
  sugarscape classic MODEL.toml [--jobs N]                  run a published model
  sugarscape calibrate CALIBRATION.toml [--jobs N]          estimate settings from moments
  sugarscape inspect FILE.snapshot                          describe a saved state
  sugarscape benchmark --agents N [--ticks N] [--threads N] [--phases]
                     [--workload fixed|starving|renewing|full|saving|materials | --full]
                                                            time one world, in default rules
                                                            (starving) or another workload
  sugarscape fork --agents N [--ticks N] [--workload W]   what copying a world costs, and how
                                                            fast two branches diverge
  sugarscape suite [--largest N] [--runs N] [--threads N]   time every workload, 1,000 founders up

Traces go to stderr as JSON lines; RUST_LOG selects them (default info).";

/// The command line.
pub struct Runner;

impl Runner {
    /// Run the process's arguments: 0 on success, 1 on failure, 2 on misuse.
    pub fn launch() -> ExitCode {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let result = match args.as_slice() {
            ["run", file, options @ ..] => Self::study(file, options, false),
            ["sweep", file, options @ ..] => Self::study(file, options, true),
            ["compare", control, treated] => Self::compare(control, treated),
            ["replay", directory] => Self::replay(directory),
            ["validate", directory] => Self::validate(directory),
            ["reproduce", directory] => Self::reproduce(directory, None),
            ["reproduce", directory, "--jobs", jobs] => Self::reproduce(directory, Some(jobs)),
            ["classic", file] => Self::classic(file, None),
            ["classic", file, "--jobs", jobs] => Self::classic(file, Some(jobs)),
            ["calibrate", file] => Self::calibrate(file, None),
            ["calibrate", file, "--jobs", jobs] => Self::calibrate(file, Some(jobs)),
            ["inspect", file] => Self::inspect(file),
            ["benchmark", options @ ..] => Self::benchmark(options),
            ["fork", options @ ..] => Self::fork(options),
            ["suite", options @ ..] => Self::suite(options),
            _ => {
                let _ = writeln!(std::io::stderr(), "{USAGE}");
                return ExitCode::from(2);
            }
        };
        let printed =
            result.and_then(|text| Ok(writeln!(std::io::stdout(), "{}", text.trim_end())?));
        match printed {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                let _ = writeln!(std::io::stderr(), "error: {error}");
                ExitCode::FAILURE
            }
        }
    }

    fn study(file: &str, options: &[&str], sweep: bool) -> Result<String, Error> {
        let verb = if sweep { "sweep" } else { "run" };
        let command = [&["sugarscape", verb, file], options].concat().join(" ");
        let mut options = options;
        let mut parent = PathBuf::from("results");
        let mut workers = std::thread::available_parallelism()?.get();
        while let [option, value, rest @ ..] = options {
            match *option {
                "--out" => parent = value.into(),
                "--jobs" => workers = value.parse()?,
                _ => return Err(format!("unknown option {option}").into()),
            }
            options = rest;
        }
        if let [option, ..] = options {
            return Err(format!("{option} needs a value").into());
        }
        let source = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
        let experiment = Experiment::parse(&source).map_err(|error| format!("{file}: {error}"))?;
        if source.parse::<toml::Table>()?.contains_key("sweep") != sweep {
            let other = if sweep { "run" } else { "sweep" };
            return Err(format!("{file}: use `sugarscape {other}` for this experiment").into());
        }

        Telemetry::log();
        let directory = Study::execute(&experiment, &source, &parent, workers, &command)?;
        let mut report = vec![format!("{}\n", directory.display())];
        let control = Manifest::load(&directory.join(&experiment.arms[0].name))?;
        let mut comparisons = Vec::with_capacity(experiment.arms.len() - 1);
        for arm in &experiment.arms[1..] {
            let treated = Manifest::load(&directory.join(&arm.name))?;
            comparisons.push(Comparison::between(&control, &treated)?);
        }
        Comparison::adjust(&mut comparisons);
        report.extend(comparisons.iter().map(ToString::to_string));
        Ok(report.join("\n"))
    }

    fn compare(control: &str, treated: &str) -> Result<String, Error> {
        let (control, treated) = (Path::new(control), Path::new(treated));
        let comparison = Comparison::between(&Manifest::load(control)?, &Manifest::load(treated)?)?;
        let mut comparisons = [comparison];
        Comparison::adjust(&mut comparisons);
        Ok(comparisons[0].to_string())
    }

    fn replay(directory: &str) -> Result<String, Error> {
        let manifest = Manifest::load(Path::new(directory))?;
        Telemetry::log();
        manifest.replay()?;
        Ok(format!("{} runs of {} ticks reproduced", manifest.runs.len(), manifest.ticks))
    }

    fn validate(directory: &str) -> Result<String, Error> {
        let experiment = Record::validate(Path::new(directory))?;
        let (arms, seeds) = (experiment.arms.len(), experiment.replications);
        Ok(format!("{arms} arms of {seeds} seeds agree with their record and with one another"))
    }

    fn reproduce(directory: &str, jobs: Option<&str>) -> Result<String, Error> {
        let available = std::thread::available_parallelism()?.get();
        let workers = jobs.map_or(Ok(available), str::parse)?;
        Telemetry::log();
        let files = Record::reproduce(Path::new(directory), workers)?;
        Ok(format!("{files} files reproduced"))
    }

    fn classic(file: &str, jobs: Option<&str>) -> Result<String, Error> {
        let source = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
        let study = Classic::parse(&source).map_err(|error| format!("{file}: {error}"))?;
        let available = std::thread::available_parallelism()?.get();
        let workers = jobs.map_or(Ok(available), str::parse)?;
        Telemetry::log();
        study.report(workers)
    }

    fn calibrate(file: &str, jobs: Option<&str>) -> Result<String, Error> {
        let source = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
        let directory = Path::new(file).parent().unwrap_or(Path::new("."));
        let calibration =
            Calibration::parse(&source, directory).map_err(|error| format!("{file}: {error}"))?;
        let available = std::thread::available_parallelism()?.get();
        let workers = jobs.map_or(Ok(available), str::parse)?;
        Telemetry::log();
        Ok(calibration.estimate(workers, &AtomicBool::new(false))?.to_string())
    }

    fn inspect(file: &str) -> Result<String, Error> {
        let bytes = std::fs::read(file).map_err(|error| format!("{file}: {error}"))?;
        let simulation = Simulation::restore(&bytes)?;
        // A state has no flows; report only the stocks.
        let stocks = Metrics::observe(&simulation, &Flows::default());
        Ok(serde_json::to_string_pretty(&json!({
            "fingerprint": simulation.fingerprint(),
            "tick": simulation.tick(),
            "population": stocks.population,
            "available": stocks.available,
            "mean_wealth": stocks.mean_wealth,
            "median_wealth": stocks.median_wealth,
            "gini": stocks.gini,
            "welfare": stocks.welfare,
            "descendants": stocks.descendants,
            "mean_cash": stocks.mean_cash,
            "treasury": stocks.treasury,
            "capital": stocks.capital,
            "debt": stocks.debt,
            "vault": stocks.vault,
            "deficit": stocks.deficit,
            "config": simulation.config(),
        }))?)
    }

    fn benchmark(mut options: &[&str]) -> Result<String, Error> {
        let mut benchmark = Benchmark {
            agents: 0,
            ticks: 100,
            phases: false,
            workload: Workload::Starving,
            threads: NonZeroUsize::MIN,
        };
        while let [option, rest @ ..] = options {
            options = match (*option, rest) {
                ("--phases", _) => {
                    benchmark.phases = true;
                    rest
                }
                ("--full", _) => {
                    benchmark.workload = Workload::Full;
                    rest
                }
                ("--workload", [value, rest @ ..]) => {
                    benchmark.workload = value.parse()?;
                    rest
                }
                ("--agents", [value, rest @ ..]) => {
                    benchmark.agents = value.parse()?;
                    rest
                }
                ("--threads", [value, rest @ ..]) => {
                    benchmark.threads = value.parse()?;
                    rest
                }
                ("--ticks", [value, rest @ ..]) => {
                    benchmark.ticks = value.parse()?;
                    rest
                }
                _ => return Err(format!("unknown or incomplete option {option}").into()),
            };
        }
        if benchmark.agents == 0 || benchmark.ticks == 0 {
            return Err("give positive --agents and --ticks".into());
        }
        Ok(serde_json::to_string_pretty(&benchmark.run()?)?)
    }

    fn fork(mut options: &[&str]) -> Result<String, Error> {
        let mut fork = Fork { agents: 0, workload: Workload::Starving, ticks: 100 };
        while let [option, value, rest @ ..] = options {
            match *option {
                "--agents" => fork.agents = value.parse()?,
                "--ticks" => fork.ticks = value.parse()?,
                "--workload" => fork.workload = value.parse()?,
                _ => return Err(format!("unknown option {option}").into()),
            }
            options = rest;
        }
        if fork.agents == 0 || !options.is_empty() {
            return Err("give positive --agents, and a value for every option".into());
        }
        Ok(serde_json::to_string_pretty(&fork.run()?)?)
    }

    fn suite(mut options: &[&str]) -> Result<String, Error> {
        let mut suite = Suite { largest: 10_000_000, runs: None, threads: NonZeroUsize::MIN };
        while let [option, value, rest @ ..] = options {
            match *option {
                "--largest" => suite.largest = value.parse()?,
                "--runs" => suite.runs = Some(value.parse()?),
                "--threads" => suite.threads = value.parse()?,
                _ => return Err(format!("unknown option {option}").into()),
            }
            options = rest;
        }
        if let [option, ..] = options {
            return Err(format!("{option} needs a value").into());
        }
        if suite.largest < 1_000 || suite.runs == Some(0) {
            return Err("give --largest of at least 1000 and positive --runs".into());
        }
        suite.report()
    }
}
