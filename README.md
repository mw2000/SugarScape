# Sugarscape

A deterministic artificial economy in Rust. Agents with limited sight compete
for sugar and spice on a grid, eat, barter with neighbors, have children, and
leave them what they own. Any run can be repeated bit for bit,
branched from a snapshot, and compared with a counterfactual over many seeds.

It starts from Epstein and Axtell's *Growing Artificial Societies* (1996) and
replaces an earlier Python model, kept in [`legacy/`](legacy). The aim is a
laboratory for artificial economies; today it covers goods, families, and barter.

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
prices, audited accounts of each good, snapshots, replay, paired experiments,
sweeps, inequality, welfare and mobility statistics, and Parquet output. Spice,
trade, births, and inheritance are off unless an experiment sets them.

Not started: money, markets beyond neighbors, government, taxes or UBI,
learning, Python bindings, and parallelism within one world.
[`ROADMAP.md`](ROADMAP.md) lists what each must prove before it is accepted.

Other limits: every agent follows the same rules, all founders start at age
zero, and nobody replaces the dead in a world without births.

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
| 1,000 | 363 | 6.0 M | 13,161 | 0.07 / 0.16 | 3 MiB |
| 10,000 | 3,210 | 6.8 M | 1,579 | 0.55 / 1.36 | 6 MiB |
| 100,000 | 33,905 | 5.1 M | 118 | 7.5 / 20.5 | 29 MiB |
| 1,000,000 | 374,662 | 3.4 M | 7.6 | 114 / 280 | 270 MiB |
| 10,000,000 | 4,063,793 | 1.8 M | 0.26 | 3,545 / 5,599 | 2,693 MiB |

With spice, trade, births, and inheritance (`--full`):

| Founders | Survivors | Agent-steps/s | Ticks/s | Tick p50 / p99, ms | Peak memory |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 993 | 2.8 M | 4,466 | 0.21 / 0.38 | 4 MiB |
| 10,000 | 5,336 | 2.6 M | 658 | 1.40 / 3.01 | 7 MiB |
| 100,000 | 28,620 | 2.0 M | 66 | 13.1 / 48.9 | 39 MiB |

Agent-steps count only the living. Peak memory includes a snapshot and a
restored copy. Choosing a cell is the largest phase in both. Reproduce a row
with `sugarscape benchmark --agents N --ticks T [--full]`.

## Learn more

- [`ARCHITECTURE.md`](ARCHITECTURE.md): the rules of a tick, and why.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): checks and conventions.
- [`research/literature.md`](research/literature.md): sources and comparisons.
