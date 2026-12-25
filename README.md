# Sugarscape

A deterministic artificial economy in Rust. Agents with limited sight compete
for sugar on a grid, eat, and starve. Any run can be repeated bit for bit,
branched from a snapshot, and compared with a counterfactual over many seeds.

It starts from Epstein and Axtell's *Growing Artificial Societies* (1996) and
replaces an earlier Python model, kept in [`legacy/`](legacy). The aim is a
laboratory for artificial economies; today it is the first layer of one.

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

Working: bounded and toroidal grids, two-peak and scattered landscapes,
regrowth, shocks, synchronous conflict resolution, metabolism, death, audited
sugar accounts, snapshots, replay, paired experiments, sweeps, inequality
statistics, and Parquet output.

Not started: births, inheritance, trade, money, markets, government, taxes or
UBI, learning, Python bindings, and parallelism within one world.
[`ROADMAP.md`](ROADMAP.md) lists what each must prove before it is accepted.

Other limits: agents follow one greedy rule, all are born at tick zero, and
there is no replacement of the dead, so long runs study a shrinking cohort.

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
| 1,000 | 363 | 6.2 M | 13,738 | 0.06 / 0.15 | 3 MiB |
| 10,000 | 3,210 | 6.7 M | 1,554 | 0.57 / 1.30 | 5 MiB |
| 100,000 | 33,905 | 5.4 M | 123 | 7.1 / 19.6 | 21 MiB |
| 1,000,000 | 374,662 | 4.1 M | 9.2 | 96 / 258 | 181 MiB |
| 10,000,000 | 4,063,793 | 2.0 M | 0.29 | 3,507 / 4,901 | 1,770 MiB |

Agent-steps count only the living; about 60% of founders starve during these
runs. Peak memory includes a snapshot and a restored copy. Choosing a cell takes about 80% of a tick at one million agents.
Reproduce a row with `sugarscape benchmark --agents N --ticks T`.

## Learn more

- [`ARCHITECTURE.md`](ARCHITECTURE.md): the rules of a tick, and why.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): checks and conventions.
- [`research/literature.md`](research/literature.md): sources and comparisons.
