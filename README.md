# Sugarscape

A deterministic artificial economy in Rust. Agents with limited sight compete
for sugar and spice on a grid, eat, barter with neighbors, trade at auction,
work for firms, pay taxes, have children, and leave them what they own. Any run can be repeated bit for bit,
branched from a snapshot, and compared with a counterfactual over many seeds.

It starts from Epstein and Axtell's *Growing Artificial Societies* (1996) and
replaces an earlier Python model, kept in [`legacy/`](legacy). The aim is a
laboratory for artificial economies; today it covers goods, families, markets,
firms, a bank, and taxes.

## Run it

Rust 1.90 or newer:

```sh
cargo build --release
target/release/sugarscape run experiments/inequality.toml
target/release/sugarscape sweep experiments/scarcity.toml
target/release/sugarscape compare results/inequality/vision results/inequality/both
target/release/sugarscape replay results/inequality/both
target/release/sugarscape inspect results/inequality/both/1.snapshot
target/release/sugarscape benchmark --agents 100000
```

Each arm of a study is a directory with a `manifest.json`, and per seed a
Parquet file of ticks and a final snapshot. `replay` reruns an arm from its
manifest and names the first interval where a fingerprint differs. A study
never overwrites earlier results.

An experiment is a TOML file: a shared `[world]`, then `[[arms]]` that
override it or add shocks, or a `[sweep]` over settings. `branch = 100` runs
one common past per seed and splits it at tick 100. The files in
[`experiments/`](experiments) are examples, and
[their notes](experiments/README.md) hold the results.

## What exists

Working: bounded and toroidal grids, two-peak and scattered landscapes, one or
two goods, regrowth, shocks, synchronous conflict resolution, metabolism,
death, births paid for by parents, inheritance, bilateral barter at whole-unit
prices, money, uniform-price and discriminatory call auctions, taxes on sales,
income, wealth and estates, universal or targeted transfers paid from a real
treasury, money creation, firms that hire at a labor auction, invest, and can
automate, a bank that lends by creating money and can fail, votes on an income
tax, audited accounts of goods, capital, money and debt, snapshots,
replay, paired experiments, sweeps, inequality, welfare and mobility statistics,
and Parquet output. Python bindings offer batches of worlds, Gymnasium and
PettingZoo environments, and planners that set taxes. Everything beyond one good
and death is off unless an experiment sets it.

Not started: public goods, credit between agents, and several jurisdictions.
[`ROADMAP.md`](ROADMAP.md) lists what each must prove before it is accepted.

Other limits: agents decide only where to go, how much to value money, and what
to demand on a sale, and barter and have children by rule; all founders start
at age zero, nobody replaces the dead in a world without births, and the
auctions ignore distance. Firms follow fixed rules, never enter or exit, and
make the same goods as the land.

## Python

```sh
pip install ./crates/python
```

One agent, a whole society, or a tax planner can be controlled from outside;
everyone else follows the built-in rules. See
[`crates/python`](crates/python/README.md) for the interfaces and
[the notes](experiments/README.md) for two trained baselines.

## Observability

Traces are JSON lines on stderr. Each arm and seed is one root span that
records its busy time when it closes; `RUST_LOG=debug` adds a span per tick and
`trace` one per phase. `benchmark --phases` adds up phase times. Spans are not
exported to a tracing backend.

## Speed

One thread, 4 cells per agent, default rules, 100 ticks from founding (20 for
ten million), on a 4-core 2.6 GHz Intel Xeon cloud machine, Rust 1.101, thin
LTO, overflow checks on. Medians of three runs; one run for ten million.

| Founders | Survivors | Agent-steps/s | Ticks/s | Tick p50 / p99, ms | Peak memory |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 363 | 5.1 M | 11,319 | 0.07 / 0.18 | 3 MiB |
| 10,000 | 3,210 | 5.4 M | 1,259 | 0.70 / 1.60 | 6 MiB |
| 100,000 | 33,905 | 4.8 M | 109 | 7.8 / 21.6 | 32 MiB |
| 1,000,000 | 374,662 | 3.0 M | 6.7 | 132 / 331 | 303 MiB |
| 10,000,000 | 4,063,793 | 1.6 M | 0.24 | 4,133 / 6,403 | 3,032 MiB |

With spice, barter, births, inheritance, auctions, an income tax, and a basic
income (`--full`):

| Founders | Survivors | Agent-steps/s | Ticks/s | Tick p50 / p99, ms | Peak memory |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 191 | 1.1 M | 2,758 | 0.30 / 0.78 | 4 MiB |
| 10,000 | 1,484 | 1.2 M | 311 | 2.80 / 8.65 | 7 MiB |
| 100,000 | 10,038 | 0.7 M | 19 | 47.7 / 159 | 42 MiB |

Agent-steps count only the living. Peak memory includes a snapshot and a
restored copy. Choosing a cell is the largest phase of the default world; with
everything on, auctions take 59% of a tick at 100,000 founders. Reproduce a row
with `sugarscape benchmark --agents N --ticks T [--full]`.

From Python, a tick in which every agent observes and chooses a path runs at
1.8 M agent-steps/s on one thread and 3.7 M on four, for 256 worlds of 400
founders over 100 ticks. That includes building the arrays and a trivial policy
in `NumPy`.

## Learn more

- [`ARCHITECTURE.md`](ARCHITECTURE.md): the rules of a tick, and why.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): checks and conventions.
- [`research/literature.md`](research/literature.md): sources and comparisons.
