# Sugarscape

A deterministic artificial economy in Rust. Agents with limited sight compete
for sugar and spice on a grid, eat, barter with neighbors, trade at auction,
work for firms, pay taxes, have children, and leave them what they own. Any run can be repeated bit for bit,
branched from a snapshot, and compared with a counterfactual over many seeds.

It starts from Epstein and Axtell's *Growing Artificial Societies* (1996) and
replaces an earlier Python model, kept in [`legacy/`](legacy). The aim is a
laboratory for artificial economies; today it covers goods, families, markets,
firms, a bank, and taxes.

## Start in Python

With Python 3.11 and Rust 1.90 or newer:

```sh
git clone https://github.com/mw2000/sugarscape && cd sugarscape
pip install './crates/python[plot]'
```

```python
import sugarscape as ss

results = ss.experiment(
    {"agents": 400, "metabolism": [2, 2]},
    arms={"peaks": {}, "scattered": {"landscape": "scattered"}},
    ticks=200,
    replications=30,
)
results.summary(["population", "gini"])
results.plot("gini")
```

This runs 60 worlds, compares them seed by seed, and shows that clustering the same land into two peaks
kills more people and leaves the rest richer, but hardly less equal. The [notebooks](notebooks/README.md) take such
questions further, and [`crates/python`](crates/python/README.md) explains the interface, including
Gymnasium and PettingZoo environments.

## Start on the command line

```sh
cargo build --release
target/release/sugarscape run experiments/inequality.toml
target/release/sugarscape sweep experiments/scarcity.toml
target/release/sugarscape compare results/inequality/vision results/inequality/both
target/release/sugarscape replay results/inequality/both
target/release/sugarscape validate results/inequality
target/release/sugarscape reproduce results/inequality
target/release/sugarscape classic models/yard-sale.toml
target/release/sugarscape calibrate calibration/recovery.toml
target/release/sugarscape inspect results/inequality/both/1.snapshot
target/release/sugarscape benchmark --agents 100000
```

Each arm of a study is a directory with a `manifest.json`, and per seed a
Parquet file of ticks and a final snapshot. `replay` reruns an arm from its
manifest and names the first interval where a fingerprint differs. A study
never overwrites earlier results. Its `study.json` records the command, the
program, the machine, and a BLAKE3 hash of every file; `validate` checks the
files against it and against one another without simulating, and `reproduce`
runs the experiment again and requires the same files.

An experiment is a TOML file: a shared `[world]`, then `[[arms]]` that
override it or add shocks, or a `[sweep]` over settings. `branch = 100` runs
one common past per seed and splits it at tick 100; from there arms may differ in
shocks and in the settings a running world can change, which a study refuses to
mix up with the others and names. In an arm, `"government.transfer" = 0` changes one setting and
`government = { transfer = 0 }` replaces them all. The files in
[`experiments/`](experiments) are examples, and
[their notes](experiments/README.md) hold the results. `calibrate` estimates settings from moments,
against [public data](data/README.md) or a known truth, as [`calibration/`](calibration/README.md) describes.

Besides those tables a file sets `version = 1`, a `name`, `ticks` up to 100,000, the first `seed`, and
`replications` up to 10,000 consecutive seeds, and may set `branch` and `checkpoint`, the ticks between
recorded fingerprints (50). An arm has a `name`, a `world`, `shocks = [{ tick = 100, amount = 4 }]`,
the sugar removed per cell, and `interventions`, changes to the running world at later ticks:
`[{ tick = 150, world = { "industry.productivity" = 20000 }, destroy_capital = 5000 }]`. Arms that
agree on every change up to a tick share their past up to it, so a branch can nest in another. ADR
16 of [`ARCHITECTURE.md`](ARCHITECTURE.md) lists what may change while a world runs, and why the rest
may not. `run` reports, for every outcome, a paired t test and its p-value adjusted by Holm's method
for all the tests it prints. The keys of `[world]` are the fields of the engine's `Config`, explained in
its Rust documentation and by `help(ss.World)` in Python, with the same names. Two commands print the
reference from the code:

```sh
target/release/sugarscape        # every command and option
python -c "import json, sugarscape as ss; print(json.dumps(ss.defaults(), indent=1))"  # every setting
```

## Use it from Rust

The engine is a library without IO. [`crates/engine`](crates/engine/README.md) shows a world stepped,
saved, and restored, and `cargo doc --open -p sugarscape-engine` documents every type. Until it is
published, depend on it from Git:

```toml
sugarscape-engine = { git = "https://github.com/mw2000/sugarscape" }
```

## What is guaranteed to repeat

A world is a function of its settings, its seed, its interventions, and the model version,
`ss.MODEL_VERSION`.
On any 64-bit little-endian machine, the same four give the same history, bit for bit and at every
tick:

- with any number of workers or threads, and from Python or the command line, which share one
  experiment code;
- after a snapshot is restored, and in every arm of a branched study up to the branch;
- for every other random decision when one setting changes, since each kind of draw has a key of its
  own. Two arms of a seed therefore start from the same map, places, and traits unless they differ in
  those settings.

`sugarscape replay` reruns an arm from its manifest and names the first interval where a fingerprint
differs. DST, fuzzing, E2E, and the checks of the Python package test these promises on every push. Not promised: the same history after
a change of model version, which a change that alters any history must make; snapshots that a
different version can read; and the last digits of floating-point statistics on another platform,
although every count and sum behind them is an exact integer. To let others repeat a result, give the
commit, the model version, and the experiment file or script; a study from the command line also keeps
a manifest per arm and a record that `sugarscape validate` and `sugarscape reproduce` check. In Python, `Economy.fingerprint` hashes the whole state:

```python
import sugarscape as ss

once = ss.Economy(seed=3, agents=400).run(100)
twice = ss.Economy(seed=3, agents=400).run(40).run(60)
assert once.fingerprint == twice.fingerprint
```

## What exists

Working: bounded and toroidal grids, two-peak and scattered landscapes, one or
two goods, regrowth, shocks, synchronous conflict resolution, metabolism,
death, births paid for by parents, inheritance, bilateral barter at whole-unit
prices, money, uniform-price and discriminatory call auctions, taxes on sales,
income, wealth and estates, universal or targeted transfers paid from a real
treasury, money creation, firms that hire at a labor auction, invest, and can
automate, set their own prices, open and close, a bank that lends by creating money, can fail, and keeps savers' deposits, votes on an income
tax, audited accounts of goods, capital, money and debt, snapshots,
replay, paired experiments, sweeps, inequality, welfare and mobility statistics,
and Parquet output. Python bindings offer batches of worlds, Gymnasium and
PettingZoo environments, and planners that set taxes. Everything beyond one good
and death is off unless an experiment sets it.

Not started: public goods, credit between agents, and several jurisdictions.
[`ROADMAP.md`](ROADMAP.md) lists what each must prove before it is accepted.

Other limits: agents decide only where to go, how much to value money, and what
to demand on a sale, and barter and have children by rule; founders start
at age zero unless `mixed_ages` is set, nobody replaces the dead in a world without births, and the
auctions ignore distance. Firms follow simple rules, cannot merge or borrow to
invest, and make the same goods as the land.

## Observability

Traces are JSON lines on stderr. Each arm and seed is one root span that
records its busy time when it closes; `RUST_LOG=debug` adds a span per tick and
`trace` one per phase. `benchmark --phases` adds up phase times. Spans are not
exported to a tracing backend.

## Speed

One thread, 4 cells per agent, default rules, 100 ticks from founding (20 for
ten million), on a cloud machine with 2 cores and 4 hardware threads (2.6 GHz
Intel Xeon), Rust 1.101, thin LTO, overflow checks on. Medians of three runs;
one run for ten million. "Before" is the engine ahead of Milestone 7, commit
`dddd5ac`, in runs interleaved with the others.

| Founders | Survivors | Before | Agent-steps/s | Ticks/s | Tick p50 / p99, ms | Peak memory |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 363 | 5.6 M | 12.3 M | 27,200 | 0.03 / 0.09 | 3 MiB |
| 10,000 | 3,210 | 5.5 M | 12.0 M | 2,780 | 0.31 / 0.80 | 6 MiB |
| 100,000 | 33,905 | 4.8 M | 6.9 M | 157 | 5.5 / 15.8 | 34 MiB |
| 1,000,000 | 374,662 | 3.1 M | 3.6 M | 7.9 | 110 / 294 | 318 MiB |
| 10,000,000 | 4,063,793 | 1.7 M | 2.2 M | 0.32 | 2,960 / 4,907 | 3,216 MiB |

With every mechanism: spice, barter, births, inheritance, auctions, an income
tax, a basic income, firms, and a bank (`--full`):

| Founders | Survivors | Before | Agent-steps/s | Ticks/s | Tick p50 / p99, ms | Peak memory |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 314 | 1.0 M | 1.5 M | 3,060 | 0.29 / 0.58 | 4 MiB |
| 10,000 | 3,468 | 1.0 M | 1.4 M | 273 | 3.1 / 6.8 | 9 MiB |
| 100,000 | 26,211 | 0.5 M | 0.8 M | 16 | 53 / 126 | 61 MiB |

Deposits (ADR 16) add 8 bytes to every agent, whether anyone saves or not: peak memory at a
million founders rises from 316 to 332 MiB. Speed did not change beyond the spread between runs.
Agent-steps/s over 100 ticks, medians of five runs interleaved with those of commit `b180108`
before them, with the range:

| World | Before | After |
| --- | ---: | ---: |
| default rules, 100,000 founders | 6.77 M (6.02–7.52) | 7.20 M (6.03–7.55) |
| default rules, 1,000,000 founders | 2.41 M (2.18–2.42) | 2.32 M (2.23–2.39) |
| `--full`, 100,000 founders | 0.65 M (0.60–0.67) | 0.61 M (0.60–0.71) |
| `--workload saving`: `--full` with half of all money on deposit | | 0.64 M (0.56–0.70) |

Materials (ADR 18) add 8 bytes to every firm and nothing to agents: peak memory at a million
founders is 331.7 MiB before and 331.6 after. Speed did not change beyond the spread between runs,
which was wide on this machine. The same measure against commit `21bdeee`:

| World | Before | After |
| --- | ---: | ---: |
| default rules, 100,000 founders | 6.09 M (4.74–7.11) | 6.24 M (5.24–7.07) |
| default rules, 1,000,000 founders | 2.04 M (1.86–2.35) | 2.06 M (1.88–2.44) |
| `--full`, 100,000 founders | 0.57 M (0.46–0.65) | 0.53 M (0.45–0.64) |
| `--workload materials`: `--full` with a fifth of a unit of materials | | 0.58 M (0.50–0.64) |

`--threads` shares the work of one world, with the same history. It pays only
in large ones. Agent-steps/s, medians of three; the last two rows are single
runs of 20 ticks:

| World | 1 thread | 2 threads | 4 threads |
| --- | ---: | ---: | ---: |
| 10,000 founders | 12.0 M | 9.9 M | 10.5 M |
| 100,000 founders | 6.9 M | 7.6 M | 8.8 M |
| 1,000,000 founders | 3.6 M | 5.2 M | 6.9 M |
| 100,000 founders, `--full` | 0.80 M | 0.80 M | 0.87 M |
| 10,000,000 founders | 2.2 M | | 4.8 M |
| 1,000,000 founders, `--full` | 0.51 M | | 0.70 M |

Agent-steps count only the living. Peak memory includes a snapshot and a
restored copy. Choosing a cell takes 65% of a tick at a million founders with
default rules; with everything on, the auctions for goods take 51% at 100,000.
[ADR 4](ARCHITECTURE.md) says what was tried and left out. Reproduce a row with
`sugarscape benchmark --agents N --ticks T [--threads N] [--full]`.

From Python, a tick in which every agent observes and chooses a path runs at
1.8 M agent-steps/s on one thread and 3.9 M on four, for 256 worlds of 400
founders over 100 ticks. That includes building the arrays and a trivial policy
in `NumPy`.

## Learn more

- [`ARCHITECTURE.md`](ARCHITECTURE.md): the rules of a tick, and why.
- [`models/`](models/README.md): four published models, Sugarscape by the book among them, and how closely they are reproduced.
- [`ROADMAP.md`](ROADMAP.md): what comes next, and what limits today's results.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): checks, conventions, and how to add a mechanism.
- [`research/literature.md`](research/literature.md): sources and comparisons.
- [`research/counterfactual.md`](research/counterfactual.md): parallel simulation, cloning, and why branches copy whole worlds.
- [`CITATION.cff`](CITATION.cff): how to cite. Name the commit you ran, since rules change between versions.
