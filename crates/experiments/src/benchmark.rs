use std::fs;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::num::NonZeroUsize;
use std::str::FromStr;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sugarscape_classics::{Board, Move, Segregation};
use sugarscape_engine::{Config, Credit, Government, Industry, Market, Simulation};
use sugarscape_metrics::Metrics;

use crate::telemetry::Telemetry;
use crate::{Error, Threads};

/// Rules of a timed world. All of them have four cells per founder and one good unless named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Workload {
    /// Default rules, with an endowment that outlasts any benchmark, so that nobody dies.
    Fixed,
    /// Default rules: about two in three founders starve, most of them early.
    Starving,
    /// Founders of mixed ages die of age and hunger, and have children who inherit.
    Renewing,
    /// Spice, barter, births, inheritance, money, government, firms, and a bank.
    Full,
    /// `Full`, with half of everyone's money on deposit at the rate the bank charges firms. Not
    /// part of the suite.
    Saving,
    /// Schelling's model, as in Mesa's example: four in five cells taken, and people move to any
    /// empty cell unless two in five of their neighbors are like them. Not the economy.
    Segregation,
    /// `Full`, with firms that use up a fifth of a unit of the other good for each unit they
    /// make. Not part of the suite.
    Materials,
}

impl Workload {
    pub(crate) const ALL: [Self; 5] =
        [Self::Fixed, Self::Starving, Self::Renewing, Self::Full, Self::Segregation];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Starving => "starving",
            Self::Renewing => "renewing",
            Self::Full => "full",
            Self::Saving => "saving",
            Self::Segregation => "segregation",
            Self::Materials => "materials",
        }
    }

    pub(crate) fn config(self, agents: u32, side: u32) -> Config {
        let mut config = Config { width: side, height: side, agents, ..Config::default() };
        match self {
            Self::Fixed => config.wealth = Config::WEALTH_MAX,
            Self::Starving | Self::Segregation => {}
            Self::Renewing => {
                config.lifespan = [60, 100];
                config.mixed_ages = true;
                config.fertility = Some([12, 50]);
                config.inheritance = true;
            }
            Self::Full | Self::Saving | Self::Materials => {
                config.spice = Some(config.metabolism);
                config.trade = 16;
                config.lifespan = [60, 100];
                config.fertility = Some([12, 50]);
                config.inheritance = true;
                config.cash = 1_000;
                config.market = Some(Market::default());
                config.government = Some(Government {
                    income_tax: vec![[0, 2_500]],
                    transfer: 1 << 18,
                    ..Government::default()
                });
                config.industry = Some(Industry {
                    firms: (agents / 50).clamp(1, Config::FIRMS_MAX),
                    materials: if self == Self::Materials { 2_000 } else { 0 },
                    ..Industry::default()
                });
                let credit = Credit::default();
                config.credit = Some(match self {
                    Self::Saving => {
                        Credit { saving: 5_000, deposit_rate: credit.interest, ..credit }
                    }
                    _ => credit,
                });
            }
        }
        config
    }
}

impl FromStr for Workload {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self, Error> {
        let mut known = Self::ALL.into_iter().chain([Self::Saving, Self::Materials]);
        let found = known.find(|workload| workload.name() == name);
        found.ok_or_else(|| format!("unknown workload {name}").into())
    }
}

/// Times one population in this process, so that peak memory belongs to it alone.
pub(crate) struct Benchmark {
    pub(crate) agents: u32,
    pub(crate) ticks: u32,
    /// Break time down by phase. The instrumentation slows the run.
    pub(crate) phases: bool,
    pub(crate) workload: Workload,
    /// Threads that share the work of a tick.
    pub(crate) threads: NonZeroUsize,
}

impl Benchmark {
    /// Cells per initial agent, on the default landscape's rules.
    const CELLS_PER_AGENT: u32 = 4;

    /// Side of the smallest square map with enough cells for some founders.
    pub(crate) fn side(agents: u32) -> Result<u32, Error> {
        let cells = agents.checked_mul(Self::CELLS_PER_AGENT).ok_or("too many agents")?;
        Ok(cells.isqrt() + u32::from(cells.isqrt().pow(2) < cells))
    }

    pub(crate) fn run(&self) -> Result<Value, Error> {
        if self.workload == Workload::Segregation {
            return self.segregate();
        }
        let side = Self::side(self.agents)?;
        let config = self.workload.config(self.agents, side);
        let phases = self.phases.then(Telemetry::phases);

        let before = Self::memory("VmRSS:");
        let started = Instant::now();
        let mut simulation = Simulation::new(config)?;
        let setup = started.elapsed();

        if let Some(phases) = &phases {
            phases.clear();
        }
        let cpu = Self::cpu_seconds();
        let mut latencies = Vec::with_capacity(self.ticks as usize);
        let (mut agent_steps, mut steps, mut population_peak) = (0_u64, 0.0, 0);
        for _ in 0..self.ticks {
            let active = u32::try_from(simulation.agents().len())?;
            agent_steps += u64::from(active);
            steps += f64::from(active);
            population_peak = population_peak.max(active);
            let started = Instant::now();
            simulation.act(0, &[], &Threads(self.threads))?;
            latencies.push(started.elapsed());
        }
        let cpu = cpu.zip(Self::cpu_seconds()).map(|(before, after)| after - before);
        population_peak = population_peak.max(u32::try_from(simulation.agents().len())?);
        let stepped = Self::memory("VmHWM:");
        let phases = phases.map(|phases| phases.milliseconds());
        let stepping = latencies.iter().sum::<Duration>().as_secs_f64();
        latencies.sort_unstable();
        let quantile = |percent: usize| {
            latencies[(latencies.len() * percent).div_ceil(100) - 1].as_secs_f64() * 1e3
        };

        let started = Instant::now();
        let snapshot = simulation.snapshot();
        let snapshotting = started.elapsed();
        let started = Instant::now();
        let restored = Simulation::restore(&snapshot)?;
        let restoring = started.elapsed();
        let fingerprint = simulation.fingerprint();
        assert_eq!(restored.fingerprint(), fingerprint);
        // The world's own memory, without the program's, over the most agents it ever held.
        let per_agent = before.zip(stepped).map(|(before, stepped)| {
            stepped.saturating_sub(before) / u64::from(population_peak.max(1))
        });

        Ok(json!({
            "workload": self.workload.name(),
            "agents": self.agents,
            "survivors": simulation.agents().len(),
            "population_peak": population_peak,
            "cells": side * side,
            "ticks": self.ticks,
            "threads": self.threads,
            "agent_steps": agent_steps,
            "agent_steps_per_second": steps / stepping,
            "ticks_per_second": f64::from(self.ticks) / stepping,
            "tick_ms": { "p50": quantile(50), "p99": quantile(99), "max": quantile(100) },
            "setup_ms": setup.as_secs_f64() * 1e3,
            "snapshot_ms": snapshotting.as_secs_f64() * 1e3,
            "restore_ms": restoring.as_secs_f64() * 1e3,
            "snapshot_bytes": snapshot.len(),
            "cpu_per_wall": cpu.map(|cpu| cpu / stepping),
            "stepping_peak_rss_bytes": stepped,
            "bytes_per_agent": per_agent,
            "peak_rss_bytes": Self::memory("VmHWM:"),
            "phase_ms": phases,
            // Equal for any number of threads.
            "fingerprint": fingerprint,
        }))
    }

    /// Time Schelling's model, which has no threads and no snapshots.
    fn segregate(&self) -> Result<Value, Error> {
        // Four people to five cells, and as many people of each color as the board allows.
        let cells = self.agents.checked_mul(5).ok_or("too many agents")?.div_ceil(4);
        let side = cells.isqrt() + u32::from(cells.isqrt().pow(2) < cells);
        // Content with at least two in five like neighbors, rounded up.
        let demand = [1, 2, 3, 4, 5, 6, 7, 8].map(|all: u32| (2 * all).div_ceil(5));
        let board =
            Board { rows: side, columns: side, people: self.agents, demand, rule: Move::Random };
        let before = Self::memory("VmRSS:");
        let started = Instant::now();
        let mut town = Segregation::new(board, 0)?;
        let setup = started.elapsed();
        let cpu = Self::cpu_seconds();
        let (mut latencies, mut moves) = (Vec::with_capacity(self.ticks as usize), 0_u64);
        for _ in 0..self.ticks {
            let started = Instant::now();
            moves += u64::from(town.step());
            latencies.push(started.elapsed());
        }
        let cpu = cpu.zip(Self::cpu_seconds()).map(|(before, after)| after - before);
        let stepped = Self::memory("VmHWM:");
        let stepping = latencies.iter().sum::<Duration>().as_secs_f64();
        latencies.sort_unstable();
        let quantile = |percent: usize| {
            latencies[(latencies.len() * percent).div_ceil(100) - 1].as_secs_f64() * 1e3
        };
        let (like, all) = town.surroundings().fold((0_u64, 0_u64), |(like, all), [same, other]| {
            (like + u64::from(same), all + u64::from(same + other))
        });
        // Equal only between builds of one toolchain.
        let mut hasher = DefaultHasher::new();
        town.cells().hash(&mut hasher);
        let per_agent = before
            .zip(stepped)
            .map(|(before, stepped)| stepped.saturating_sub(before) / u64::from(self.agents));
        Ok(json!({
            "workload": self.workload.name(),
            "agents": self.agents,
            "survivors": self.agents,
            "population_peak": self.agents,
            "cells": side * side,
            "ticks": self.ticks,
            "threads": 1,
            "agent_steps": u64::from(self.agents) * u64::from(self.ticks),
            "agent_steps_per_second": f64::from(self.agents) * f64::from(self.ticks) / stepping,
            "ticks_per_second": f64::from(self.ticks) / stepping,
            "tick_ms": { "p50": quantile(50), "p99": quantile(99), "max": quantile(100) },
            "setup_ms": setup.as_secs_f64() * 1e3,
            "moves": moves,
            "like": Metrics::ratio(like, all),
            "cpu_per_wall": cpu.map(|cpu| cpu / stepping),
            "stepping_peak_rss_bytes": stepped,
            "bytes_per_agent": per_agent,
            "peak_rss_bytes": stepped,
            "fingerprint": format!("{:016x}", hasher.finish()),
        }))
    }

    /// Processor time of all threads, past and present, where Linux reports it.
    fn cpu_seconds() -> Option<f64> {
        let text = fs::read_to_string("/proc/self/stat").ok()?;
        // The name in parentheses can contain spaces. User and system time are fields 14 and 15.
        let fields: Vec<&str> = text.rsplit_once(')')?.1.split_whitespace().collect();
        let ticks = fields.get(11)?.parse::<f64>().ok()? + fields.get(12)?.parse::<f64>().ok()?;
        // Linux reports hundredths of a second to programs, so runs shorter than that read zero.
        Some(ticks / 100.0)
    }

    /// Resident memory now (`VmRSS:`) or at its peak so far (`VmHWM:`), where Linux reports it.
    pub(crate) fn memory(field: &str) -> Option<u64> {
        let text = fs::read_to_string("/proc/self/status").ok()?;
        let line = text.lines().find_map(|line| line.strip_prefix(field))?;
        Some(line.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
    }
}
