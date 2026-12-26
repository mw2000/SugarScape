use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sugarscape_engine::{Government, Intervention, Simulation};

use crate::Error;
use crate::benchmark::{Benchmark, Workload};

/// What branching a world costs, and how much of the state two branches could still share.
pub(crate) struct Fork {
    pub(crate) agents: u32,
    pub(crate) workload: Workload,
    /// Ticks before the fork.
    pub(crate) ticks: u32,
}

impl Fork {
    /// Copies held at once to measure memory.
    const COPIES: usize = 9;
    /// Bytes in a page of memory, the unit a copy-on-write fork would share.
    const PAGE: usize = 4096;
    /// Ticks after the fork at which the branches are compared.
    const AFTER: [u32; 4] = [1, 2, 10, 100];

    pub(crate) fn run(&self) -> Result<Value, Error> {
        let config = self.workload.config(self.agents, Benchmark::side(self.agents)?);
        let mut simulation = Simulation::new(config)?;
        for _ in 0..self.ticks {
            simulation.step(0)?;
        }

        // Plain copying, timed one copy at a time, with all copies held to count their memory.
        let before = Benchmark::memory("VmRSS:");
        let mut copies = Vec::with_capacity(Self::COPIES);
        let mut latencies = Vec::with_capacity(Self::COPIES);
        for _ in 0..Self::COPIES {
            let started = Instant::now();
            copies.push(simulation.clone());
            latencies.push(started.elapsed());
        }
        let held = Benchmark::memory("VmRSS:");
        let copy_bytes = before.zip(held).map(|(before, held)| {
            held.saturating_sub(before) / u64::try_from(Self::COPIES).expect("few copies")
        });
        drop(copies);
        latencies.sort_unstable();
        let started = Instant::now();
        let bytes = simulation.snapshot();
        let through_bytes = Simulation::restore(&bytes)?;
        let snapshot_restore = started.elapsed();
        assert_eq!(through_bytes.fingerprint(), simulation.fingerprint());

        // Two branches that differ by one intervention, against the state at the fork.
        let intervention = match self.workload {
            Workload::Full => Intervention::Policy(Government {
                income_tax: vec![[0, 5_000]],
                ..simulation.config().government.clone().expect("a full world has a government")
            }),
            _ => Intervention::Regrowth(simulation.config().regrowth + 1),
        };
        let (mut kept, mut changed) = (simulation.clone(), simulation);
        changed.intervene(&intervention)?;
        let mut ticks = Vec::new();
        let mut comparisons = Vec::new();
        let mut done = 0;
        for after in Self::AFTER {
            while done < after {
                let started = Instant::now();
                kept.step(0)?;
                ticks.push(started.elapsed());
                changed.step(0)?;
                done += 1;
            }
            let (kept_bytes, changed_bytes) = (kept.snapshot(), changed.snapshot());
            comparisons.push(json!({
                "ticks": after,
                "written_pages": Self::differing_pages(&bytes, &kept_bytes),
                "diverged_pages": Self::differing_pages(&kept_bytes, &changed_bytes),
                "diverged_cells": Self::differing_cells(&kept, &changed),
                "diverged_agents": Self::differing_agents(&kept, &changed),
            }));
        }
        ticks.sort_unstable();
        let milliseconds = |duration: Duration| duration.as_secs_f64() * 1e3;
        Ok(json!({
            "workload": self.workload.name(),
            "agents": self.agents,
            "population": kept.agents().len(),
            "ticks_before": self.ticks,
            "intervention": intervention,
            "state_bytes": bytes.len(),
            "copy_ms": { "p50": milliseconds(latencies[Self::COPIES / 2]), "max": milliseconds(latencies[Self::COPIES - 1]) },
            "copy_rss_bytes": copy_bytes,
            "snapshot_restore_ms": milliseconds(snapshot_restore),
            "tick_ms_p50": milliseconds(ticks[ticks.len() / 2]),
            "after": comparisons,
        }))
    }

    /// Share of pages of the canonical bytes that differ. Pages past the end of the shorter
    /// count as different.
    fn differing_pages(a: &[u8], b: &[u8]) -> f64 {
        let pages = a.len().max(b.len()).div_ceil(Self::PAGE);
        let same = a.chunks(Self::PAGE).zip(b.chunks(Self::PAGE)).filter(|(a, b)| a == b).count();
        Self::share(pages - same, pages)
    }

    /// Share of cells whose goods differ.
    fn differing_cells(a: &Simulation, b: &Simulation) -> f64 {
        let (a, b) = (a.land(), b.land());
        let cells = a[0].len() + a[1].len();
        let pairs = a.iter().flatten().zip(b.iter().flatten());
        Self::share(pairs.filter(|(a, b)| a != b).count(), cells)
    }

    /// Share of everyone alive in either branch who is not alive and alike in both.
    fn differing_agents(a: &Simulation, b: &Simulation) -> f64 {
        let (a, b) = (a.agents(), b.agents());
        let alike = a.iter().filter(|agent| {
            b.binary_search_by_key(&agent.id, |other| other.id).is_ok_and(|slot| b[slot] == **agent)
        });
        let alike = alike.count();
        let either = a.len() + b.len()
            - a.iter()
                .filter(|agent| b.binary_search_by_key(&agent.id, |other| other.id).is_ok())
                .count();
        Self::share(either - alike, either.max(1))
    }

    fn share(part: usize, whole: usize) -> f64 {
        let count =
            |n: usize| f64::from(u32::try_from(n).expect("a world has fewer than 2^32 cells"));
        count(part) / count(whole.max(1))
    }
}
