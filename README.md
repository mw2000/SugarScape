# Sugarscape

A deterministic artificial economy in Rust. Agents with limited sight compete
for sugar and spice on a grid, eat, barter with neighbors, trade at auction,
work for firms, pay taxes, have children, and leave them what they own. Any run can be repeated bit for bit,
branched from a snapshot, and compared with a counterfactual over many seeds.

It starts from Epstein and Axtell's *Growing Artificial Societies* (1996) and
replaces an earlier Python model, which this repository forked from Mary C. Boardman's
[TurtleScape](https://github.com/marycboardman/TurtleScape). That model is no longer in the tree; commit
[`40e3332`](https://github.com/mw2000/sugarscape/tree/40e3332cf518f065f9fb950741921a2d10ae52ff/legacy)
is the last that holds it. The aim is a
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
target/release/sugarscape suite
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

## Watch it in a browser

[Try it at mw2000.github.io/SugarScape](https://mw2000.github.io/SugarScape/). [`crates/web`](crates/web/README.md)
is a page that runs the engine in WebAssembly, with nothing to install. It shows the map, population, inequality, and prices as a world runs, lets people pause,
step, and change its rules, and opens an experiment file or a study's snapshot to follow one arm
and seed exactly as `sugarscape run` did.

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
different version can read; and the last digits of estimates over worlds, such as intervals and
p-values, on another platform. The tables of a study are the same files on Linux and macOS. To let others repeat a result, give the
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

`sugarscape suite` reproduces this table in about nine minutes: four workloads of the economy from
1,000 to 10,000,000 founders on four cells each, every run in a process of its own, and the
Schelling model of the comparison with Mesa below. One thread per world, seed 0, on a cloud machine with 2 cores and 4
hardware threads (2.6 GHz Intel Xeon, 54 MiB of L3 cache, 7.8 GiB of memory), Rust 1.101, thin LTO,
overflow checks on, at commit `65f65b4`. Each row is the run of median speed among three, or the only
run above a million founders. "Before" is commit `b180108`, the engine ahead of Milestone 10, in a
suite run just before. The two suites were not interleaved, and small worlds vary most: in 15
interleaved runs at 1,000 founders the engine is 6% slower than before, not the 21% of this table. Each
commit of Milestone 10 reports interleaved runs against the one before it. Between the two commits the
full economy also gained deposits, finer money, and more firms opening per tick.

*Fixed* gives founders more than they can eat in the run, so nobody dies. *Starving* has the default
rules, under which most founders die early. *Renewing* starts founders at mixed ages and adds births and
inheritance. *Full* adds spice, barter, money, auctions, an income tax, a basic income, firms, and a bank.

| Workload | Founders | Ticks | Most alive | Survivors | Before | Agent-steps/s | Tick p50 / p99, ms | Bytes per agent, before → after | Peak memory |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fixed | 1,000 | 100 | 1,000 | 1,000 | 10.82 M | 8.52 M | 0.10 / 0.20 | 1,916 → 2,031 | 4 MiB |
| fixed | 10,000 | 100 | 10,000 | 10,000 | 9.79 M | 9.93 M | 1.01 / 1.14 | 324 → 378 | 5 MiB |
| fixed | 100,000 | 100 | 100,000 | 100,000 | 7.54 M | 7.55 M | 13.1 / 14.9 | 178 → 217 | 22 MiB |
| fixed | 1,000,000 | 100 | 1,000,000 | 1,000,000 | 2.55 M | 5.85 M | 169 / 193 | 161 → 198 | 191 MiB |
| fixed | 10,000,000 | 20 | 10,000,000 | 10,000,000 | 1.85 M | 4.79 M | 2,067 / 2,367 | 160 → 196 | 1,873 MiB |
| starving | 1,000 | 100 | 1,000 | 380 | 9.69 M | 9.61 M | 0.04 / 0.12 | 1,921 → 1,998 | 4 MiB |
| starving | 10,000 | 100 | 10,000 | 3,808 | 9.62 M | 9.86 M | 0.42 / 0.97 | 353 → 370 | 5 MiB |
| starving | 100,000 | 100 | 100,000 | 36,907 | 7.62 M | 8.06 M | 4.67 / 11.4 | 179 → 216 | 22 MiB |
| starving | 1,000,000 | 100 | 1,000,000 | 363,110 | 2.55 M | 5.13 M | 75.7 / 191 | 161 → 198 | 191 MiB |
| starving | 10,000,000 | 20 | 10,000,000 | 4,049,835 | 1.72 M | 4.44 M | 1,400 / 2,121 | 160 → 196 | 1,873 MiB |
| renewing | 1,000 | 100 | 2,263 | 2,261 | 6.21 M | 5.63 M | 0.17 / 0.54 | 1,113 → 1,143 | 4 MiB |
| renewing | 10,000 | 100 | 19,137 | 19,137 | 5.08 M | 4.86 M | 1.70 / 3.98 | 246 → 306 | 7 MiB |
| renewing | 100,000 | 100 | 182,187 | 182,187 | 3.05 M | 2.95 M | 26.4 / 73.0 | 172 → 212 | 39 MiB |
| renewing | 1,000,000 | 100 | 1,719,856 | 1,719,856 | 1.62 M | 2.18 M | 361 / 816 | 166 → 206 | 341 MiB |
| renewing | 10,000,000 | 20 | 10,000,000 | 4,136,500 | 1.28 M | 2.02 M | 3,589 / 4,372 | 182 → 218 | 2,081 MiB |
| full | 1,000 | 100 | 1,000 | 430 | 1.09 M | 1.14 M | 0.41 / 0.80 | 2,580 → 2,416 | 4 MiB |
| full | 10,000 | 100 | 10,000 | 4,196 | 0.97 M | 0.94 M | 4.83 / 15.2 | 613 → 668 | 8 MiB |
| full | 100,000 | 100 | 100,000 | 40,736 | 0.73 M | 0.64 M | 67.5 / 174 | 436 → 472 | 47 MiB |
| full | 1,000,000 | 20 | 1,000,000 | 448,690 | 0.37 M | 0.41 M | 1,823 / 5,027 | 413 → 450 | 431 MiB |

Agent-steps count only the living. Bytes per agent is the growth of resident memory from before founding
to the end of stepping, over the most agents alive at once; up to 10,000 founders it mostly measures the
granularity of the allocator. Peak memory is the whole process before the snapshot. Since `b180108` a world
takes 37 more bytes per agent: 28 for the copies that let agents choose in the order of their homes
(ADR 4), and 8 for deposits. Above 16.7 million founders a world has more cells than `Config::CELLS_MAX`
allows.

At a million starving founders, choosing cells takes 62% of a tick and moving 21%; at 100,000 with
every mechanism, the auctions for goods take 51% (`benchmark --phases`). [ADR 4](ARCHITECTURE.md) says
what was tried and left out.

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

`--threads` shares the work of one world, with the same history; fingerprints were equal in every run.
Agent-steps/s, the median of three runs of 100 ticks at a million starving founders, and single runs of
20 ticks below:

| World | 1 thread | 2 threads | 4 threads |
| --- | ---: | ---: | ---: |
| starving, 1,000,000 founders | 4.81 M | 5.72 M | 6.56 M |
| fixed, 10,000,000 founders | 4.83 M | | 6.41 M |
| full, 1,000,000 founders | 0.41 M | | 0.57 M |

Reproduce a row with `sugarscape benchmark --workload W --agents N --ticks T [--threads N] [--phases]`.

### Against Mesa

Schelling's model, with the same rules here and in [Mesa](https://mesa.readthedocs.io) 3.5.5 on Python
3.13: four people to five cells on a square board with edges, everyone takes a turn in a new random
order each tick, and whoever has neighbors and fewer than two in five of them alike moves to an empty
cell drawn uniformly. [`models/segregation_mesa.py`](models/segregation_mesa.py) uses Mesa's own grid,
agents, and shuffled activation. Both time 100 ticks on one thread, without setup, on the machine above.

| People | Mesa, turns/s | Here, turns/s | Ratio | Like neighbors, Mesa | Like neighbors, here | Peak memory, Mesa / here |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 0.61 M | 23.0 M | 38 | 0.8150 ± 0.0100 | 0.8045 ± 0.0093 | 98 / 2 MiB |
| 10,000 | 0.32 M | 20.6 M | 65 | 0.8142 ± 0.0022 | 0.8156 ± 0.0030 | 122 / 3 MiB |
| 100,000 | 0.20 M | 19.7 M | 100 | 0.8146 ± 0.0013 | 0.8145 ± 0.0008 | 356 / 5 MiB |

Speeds are medians of three runs: seeds 1 to 3 in Mesa, seed 0 here. The share of like neighbors after
100 ticks is a mean over seeds 1 to 10 with a 95% margin (1 to 3 for Mesa at 100,000), from
[`models/segregation-mesa.toml`](models/segregation-mesa.toml) here. The two draw different random
numbers, so they agree in distribution and not run by run; moves in a run also agree, 58,464 here against
a mean of 57,880 in Mesa at 100,000. Mesa's memory includes its interpreter. Its own example differs:
everyone is judged before the tick, and people without neighbors move. The rules of the
[public comparison](https://github.com/JuliaDynamics/ABMFrameworksComparison) count like neighbors
absolutely, which this model cannot express, so its ratios between frameworks do not carry over. Here a
move used to count empty cells up to a random one; before that was fixed in `65f65b4`, 100,000 people
ran at 2.6 M turns/s.

```sh
target/release/sugarscape benchmark --workload segregation --agents 100000
python models/segregation_mesa.py 100000 100 1    # with mesa==3.5.5
target/release/sugarscape classic models/segregation-mesa.toml
```

### At gate 7

<details>
<summary>The measurements of Milestone 7, before random ties and Milestone 10</summary>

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

Peak memory in these tables includes a snapshot and a restored copy.

</details>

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
