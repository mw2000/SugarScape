use std::fs;
use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sugarscape_engine::{Config, Credit, Government, Industry, Market, Simulation};

use crate::telemetry::Telemetry;
use crate::{Error, Threads};

/// Times one population in this process, so that peak memory belongs to it alone.
pub(crate) struct Benchmark {
    pub(crate) agents: u32,
    pub(crate) ticks: u32,
    /// Break time down by phase. The instrumentation slows the run.
    pub(crate) phases: bool,
    /// Add spice, barter, births, inheritance, money, government, firms, and a bank to the default world.
    pub(crate) full: bool,
    /// Threads that share the work of a tick.
    pub(crate) threads: NonZeroUsize,
}

impl Benchmark {
    /// Cells per initial agent, on the default landscape's rules.
    const CELLS_PER_AGENT: u32 = 4;

    pub(crate) fn run(&self) -> Result<Value, Error> {
        let cells = self.agents.checked_mul(Self::CELLS_PER_AGENT).ok_or("too many agents")?;
        let side = cells.isqrt() + u32::from(cells.isqrt().pow(2) < cells);
        let mut config =
            Config { width: side, height: side, agents: self.agents, ..Config::default() };
        if self.full {
            config.spice = Some(config.metabolism);
            config.trade = 16;
            config.lifespan = [60, 100];
            config.fertility = Some([12, 50]);
            config.inheritance = true;
            config.cash = 1_000;
            config.market = Some(Market::default());
            config.government = Some(Government {
                income_tax: vec![[0, 2_500]],
                transfer: Config::CASH_MAX,
                ..Government::default()
            });
            config.industry = Some(Industry {
                firms: (self.agents / 50).clamp(1, Config::FIRMS_MAX),
                ..Industry::default()
            });
            config.credit = Some(Credit::default());
        }
        let phases = self.phases.then(Telemetry::phases);

        let started = Instant::now();
        let mut simulation = Simulation::new(config)?;
        let setup = started.elapsed();

        if let Some(phases) = &phases {
            phases.clear();
        }
        let cpu = Self::cpu_seconds();
        let mut latencies = Vec::with_capacity(self.ticks as usize);
        let (mut agent_steps, mut steps) = (0_u64, 0.0);
        for _ in 0..self.ticks {
            let active = u32::try_from(simulation.agents().len())?;
            agent_steps += u64::from(active);
            steps += f64::from(active);
            let started = Instant::now();
            simulation.act(0, &[], &Threads(self.threads))?;
            latencies.push(started.elapsed());
        }
        let cpu = cpu.zip(Self::cpu_seconds()).map(|(before, after)| after - before);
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

        Ok(json!({
            "agents": self.agents,
            "survivors": simulation.agents().len(),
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
            "peak_rss_bytes": Self::peak_bytes(),
            "phase_ms": phases,
            // Equal for any number of threads.
            "fingerprint": fingerprint,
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

    /// Peak resident memory, where Linux reports it.
    fn peak_bytes() -> Option<u64> {
        let text = fs::read_to_string("/proc/self/status").ok()?;
        let line = text.lines().find_map(|line| line.strip_prefix("VmHWM:"))?;
        Some(line.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
    }
}
