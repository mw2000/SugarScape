# Model decisions, version 1

## Why start again?

In `legacy/main.py` the constructor receives one draw per trait for the entire cohort. The simulation loop calls the same instance repeatedly. In `sugarscape.py`, CSV identity is the current list index, births ignore the birth flag and can follow a failed survival check. `Agent()` lives at most ten years, below the minimum parental age of twenty. The children list retains dead objects and only age deaths trigger transfers. `agent.py` creates food from independent draws multiplied by vision and adds UBI without debiting any account. There is no position, rival stock or action interface. These are code-path findings, not estimates of bias.

## ADR 1: synchronous competition

Use contiguous row-major cells and a sorted living cohort. Sample locations without replacement and traits independently. IDs never change. Start every cell full. Each tick:

1. Remove up to the shock amount per cell, then grow to the local cap at the configured rate.
2. From the same occupancy image, choose among home and vacant cells along four cardinal rays. Maximize sugar, then minimize distance, then row-major index. Occupants do not block sight. Bounded edges stop a ray; toroidal edges wrap.
3. Highest seeded priority wins each destination (larger ID breaks ties). Losers stay. No swaps or fallback search. This avoids order-dependent access to vacated land; index ties introduce a directional bias.
4. Harvest the entire occupied stock, consume up to metabolism, then remove agents with zero stock or reaching lifespan. All agents start at age zero. Destroy remaining estates explicitly. No replacement, births, money or implicit transfers.
5. Reconcile opening inventories plus regeneration against closing inventories plus destruction, consumption and expired estates. Harvest moves stock between accounts. Report the surviving cohort.

This differs from sequential activation and random replacement in [NetLogo](https://ccl.northwestern.edu/netlogo/models/Sugarscape3WealthDistribution). Mortality selects survivors, so report population with inequality.

## ADR 2: isolate the transition

The engine owns no clock, files, threads or subscriber. A counter mixer keyed by seed, tick, identity and purpose isolates placement, traits and conflict draws. See [Random123](https://www.thesalmons.org/john/random123/) for the design principle; our mixer is not a validated independent-stream generator. Only mixing wraps. Scalar integer transitions define the reference; floating-point statistics never feed back. The CLI owns experiment scheduling, persistence and diagnostics. Compare canonical snapshots on the same model version and locked toolchain on 64-bit little-endian hosts. No promise of cross-version file compatibility or bit-identical floating-point analysis across platforms.

## ADR 3: measure the kernel separately

Use locked release builds. Report actual live agent steps, grid density, latency quantiles, resident memory and CPU time. Separate setup, stepping, snapshot and replay; vary population at fixed density. Trace phase spans separately because instrumentation perturbs timing. Never extrapolate a GPU or parallel result from scalar measurements.
