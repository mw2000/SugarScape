# Sugarscape

A deterministic artificial economy in Rust. Agents with limited sight compete
for sugar and spice on a grid, eat, barter with neighbors, trade at auction, pay
taxes, have children, and leave them what they own. Any run can be repeated bit for bit,
branched from a snapshot, and compared with a counterfactual over many seeds.

It starts from Epstein and Axtell's *Growing Artificial Societies* (1996) and
replaces an earlier Python model, kept in [`legacy/`](legacy). The aim is a
laboratory for artificial economies; today it covers goods, families, markets,
and taxes.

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
treasury, money creation, audited accounts of each good and of money, snapshots,
replay, paired experiments, sweeps, inequality, welfare and mobility statistics,
and Parquet output. Everything beyond one good and death is off unless an
experiment sets it.

Not started: credit, firms, public goods, learning, Python bindings, and
parallelism within one world.
[`ROADMAP.md`](ROADMAP.md) lists what each must prove before it is accepted.

Other limits: every agent follows the same rules, all founders start at age
zero, nobody replaces the dead in a world without births, and the auction
ignores distance.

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
| 1,000 | 363 | 5.4 M | 11,838 | 0.07 / 0.16 | 3 MiB |
| 10,000 | 3,210 | 5.5 M | 1,283 | 0.67 / 1.54 | 6 MiB |
| 100,000 | 33,905 | 4.5 M | 102 | 8.4 / 23.7 | 32 MiB |
| 1,000,000 | 374,662 | 3.1 M | 7.0 | 125 / 333 | 303 MiB |
| 10,000,000 | 4,063,793 | 1.7 M | 0.25 | 3,616 / 6,084 | 3,032 MiB |

With spice, barter, births, inheritance, auctions, an income tax, and a basic
income (`--full`):

| Founders | Survivors | Agent-steps/s | Ticks/s | Tick p50 / p99, ms | Peak memory |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 191 | 1.2 M | 2,904 | 0.28 / 0.78 | 4 MiB |
| 10,000 | 1,484 | 1.2 M | 312 | 2.81 / 8.80 | 7 MiB |
| 100,000 | 10,038 | 0.7 M | 19 | 46.4 / 166 | 42 MiB |

Agent-steps count only the living. Peak memory includes a snapshot and a
restored copy. Choosing a cell is the largest phase of the default world; with
everything on, auctions take 62% of a tick at 100,000 founders. Reproduce a row
with `sugarscape benchmark --agents N --ticks T [--full]`.

## Learn more

- [`ARCHITECTURE.md`](ARCHITECTURE.md): the rules of a tick, and why.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): checks and conventions.
- [`research/literature.md`](research/literature.md): sources and comparisons.
