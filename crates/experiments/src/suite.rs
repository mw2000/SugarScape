use std::fmt::Write as _;
use std::fs;
use std::num::NonZeroUsize;
use std::process::Command;

use serde_json::Value;

use crate::Error;
use crate::benchmark::Workload;

/// Every workload at every population up to a limit, each run in a process of its own so that
/// peak memory belongs to one world.
pub(crate) struct Suite {
    /// Most founders of a row.
    pub(crate) largest: u32,
    /// Runs per row; the default is three, and one above a million founders.
    pub(crate) runs: Option<u32>,
    pub(crate) threads: NonZeroUsize,
}

impl Suite {
    const POPULATIONS: [u32; 5] = [1_000, 10_000, 100_000, 1_000_000, 10_000_000];
    /// The full economy is too slow for ten million founders on one machine.
    const FULL_LARGEST: u32 = 1_000_000;
    /// Schelling's model has at most `Board::CELLS_MAX` cells.
    const SEGREGATION_LARGEST: u32 = 100_000;

    /// A Markdown table of the median run of each row, by agent-steps per second.
    pub(crate) fn report(&self) -> Result<String, Error> {
        let program = std::env::current_exe()?;
        let mut table = format!(
            "{}, {} threads per world. Each row is the run of median agent-steps/s among {}.\n\n",
            Self::processor(),
            self.threads,
            self.runs
                .map_or_else(|| "3, or 1 above a million founders".into(), |runs| runs.to_string()),
        );
        table.push_str(
            "| Workload | Founders | Ticks | Survivors | Most alive | Agent-steps/s | Ticks/s \
             | Tick p50 / p99, ms | Bytes per agent | Peak memory, MiB |\n\
             | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n",
        );
        for workload in Workload::ALL {
            let largest = match workload {
                Workload::Full => self.largest.min(Self::FULL_LARGEST),
                Workload::Segregation => self.largest.min(Self::SEGREGATION_LARGEST),
                _ => self.largest,
            };
            for agents in Self::POPULATIONS.into_iter().filter(|&agents| agents <= largest) {
                let ticks = Self::ticks(workload, agents);
                let runs = self.runs.unwrap_or(if agents > 1_000_000 { 1 } else { 3 });
                let mut results = (0..runs)
                    .map(|_| {
                        let output = Command::new(&program)
                            .args(["benchmark", "--workload", workload.name()])
                            .args(["--agents", &agents.to_string(), "--ticks", &ticks.to_string()])
                            .args(["--threads", &self.threads.to_string()])
                            .output()?;
                        if !output.status.success() {
                            let stderr = String::from_utf8_lossy(&output.stderr);
                            return Err(format!("{} at {agents}: {stderr}", workload.name()).into());
                        }
                        Ok(serde_json::from_slice::<Value>(&output.stdout)?)
                    })
                    .collect::<Result<Vec<_>, Error>>()?;
                let speed = |result: &Value| result["agent_steps_per_second"].as_f64();
                results
                    .sort_by(|a, b| speed(a).partial_cmp(&speed(b)).expect("speeds are numbers"));
                let row = &results[results.len() / 2];
                let number = |field: &str| row[field].as_f64().unwrap_or(f64::NAN);
                writeln!(
                    table,
                    "| {} | {agents} | {ticks} | {} | {} | {:.2} M | {:.1} | {:.2} / {:.2} | {} | {:.0} |",
                    workload.name(),
                    row["survivors"],
                    row["population_peak"],
                    number("agent_steps_per_second") / 1e6,
                    number("ticks_per_second"),
                    row["tick_ms"]["p50"].as_f64().unwrap_or(f64::NAN),
                    row["tick_ms"]["p99"].as_f64().unwrap_or(f64::NAN),
                    row["bytes_per_agent"],
                    number("stepping_peak_rss_bytes") / f64::from(1 << 20),
                )?;
            }
        }
        Ok(table)
    }

    /// About as much work in every row: 100 ticks, falling to 20 in the largest worlds.
    fn ticks(workload: Workload, agents: u32) -> u32 {
        let budget = if workload == Workload::Full { 20_000_000 } else { 200_000_000 };
        (budget / agents).clamp(20, 100)
    }

    /// The processor, where Linux names it.
    fn processor() -> String {
        let text = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let model = text.lines().find_map(|line| line.strip_prefix("model name"));
        let model = model.and_then(|rest| rest.split_once(':')).map_or("", |(_, name)| name.trim());
        let available = std::thread::available_parallelism().map_or(0, NonZeroUsize::get);
        format!(
            "{} with {available} hardware threads",
            if model.is_empty() { "A processor" } else { model }
        )
    }
}
