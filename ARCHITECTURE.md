# Architecture

`crates/engine` is the economy, a pure transition over integers. `crates/metrics` observes it. `crates/experiments` owns files, threads, clocks and the tracing subscriber, and `bin/sugarscape` starts it. `crates/dst`, `crates/fuzz` and `crates/e2e` attack all of these. The decisions below describe model version 2.

## Why start again?

In `legacy/main.py` the constructor receives one draw per trait for the entire cohort. The simulation loop calls the same instance repeatedly. In `sugarscape.py`, CSV identity is the current list index, births ignore the birth flag and can follow a failed survival check. `Agent()` lives at most ten years, below the minimum parental age of twenty. The children list retains dead objects and only age deaths trigger transfers. `agent.py` creates food from independent draws multiplied by vision and adds UBI without debiting any account. There is no position, rival stock or action interface. These are code-path findings, not estimates of bias.

## ADR 1: the order of a tick

Use contiguous row-major cells and living agents sorted by identity. Identities count up and are never reused. Founders get distinct cells, independent traits, age zero and the same endowment of each good; cells start full. Sugar has terraces around two maxima. Spice, when configured, has them in the other two corners. The scattered map shuffles each good's capacities, so the two maps differ only in arrangement. Every mechanism after step 4 is off by default. Each tick:

1. **Renew.** Remove up to the shock amount of each good per cell, then grow to the local cap at the configured rate.
2. **Propose.** From the same occupancy image, choose among home and vacant cells along four cardinal rays. Maximize value, then minimize distance, then row-major index. With one good, value is sugar. With two, it is `m1 * w2 * sugar + m2 * w1 * spice` for metabolisms `m` and holdings `w`: units weighted by the agent's marginal rate of substitution. Occupants do not block sight. Bounded edges stop a ray; toroidal edges wrap.
3. **Move.** The highest seeded priority wins each destination (larger ID breaks ties). Losers stay. No swaps or fallback search. This avoids order-dependent access to vacated land; index ties introduce a directional bias.
4. **Live.** Harvest everything on the cell and eat up to metabolism. Agents left without any one good, or as old as their lifespan, die and leave the map.
5. **Bequeath.** With inheritance, split each estate, good by good, equally among the children still alive after step 4; leftover units go to the eldest, one each. Without inheritance or heirs, destroy it.
6. **Trade.** Every pair of agents on adjacent cells bargains once, as in ADR 5.
7. **Breed.** In descending order of a seeded draw, each agent of fertile age holding more than one endowment of every good pairs with the eligible adjacent agent of the highest draw. Their child takes the free cell next to either of them with the most goods, then the lowest index; without one there is no birth. The parents pay the child's endowment, half each, the proposer the odd unit. The child takes each trait from either parent by a fair draw. Nobody has two children in a tick. There are no sexes.
8. **Audit.** For each good, reconcile land (opening + regrown = closing + destroyed + harvested) and hands (opening + harvested = closing + consumed + expired) separately. Inheritance, trade and endowments are transfers within hands, so any leak in them fails the second equation.

This differs from sequential activation and random replacement in [NetLogo](https://ccl.northwestern.edu/netlogo/models/Sugarscape3WealthDistribution), and from the book in that fertile neighbors need no opposite sex. Mortality selects survivors, so report population with inequality.

## ADR 2: isolate the transition

The engine owns no clock, files, threads or subscriber. A counter mixer keyed by seed, tick, identity and purpose isolates terrain, placement, traits and conflict draws, so changing the range of one trait leaves every other draw alone. See [Random123](https://www.thesalmons.org/john/random123/) for the design principle; our mixer is not a validated independent-stream generator. Only mixing wraps. Scalar integer transitions define the reference; floating-point statistics never feed back. The CLI owns experiment scheduling, persistence and diagnostics. Compare canonical snapshots on the same model version and locked toolchain on 64-bit little-endian hosts. No promise of cross-version file compatibility or bit-identical floating-point analysis across platforms.

## ADR 3: parallelize replications, not worlds

Workers take whole seeds and share nothing mutable but a counter, so the number of workers cannot affect a result. One world stays single-threaded until a parallel version reproduces its histories.

A branched study simulates each seed's common past once and restores every arm from the same snapshot. Replay always starts from tick zero, which also checks that restoring changed nothing.

## ADR 4: measure the kernel separately

Use locked release builds. Report actual live agent steps, grid density, latency quantiles, resident memory and CPU time. Separate setup, stepping, snapshot and replay; vary population at fixed density. Trace phase spans separately because instrumentation perturbs timing. Never extrapolate a GPU or parallel result from scalar measurements.

## ADR 5: barter in whole units

Preferences are Cobb-Douglas with metabolisms as exponents, as in the book, where trade happens at the geometric mean of two marginal rates of substitution. Fractional prices would need floating point or rounding that can hurt one side, so a deal is one unit of one good for a whole number of units of the other. The most a buyer pays, and the least a seller takes, are the prices at which their marginal rate *after* the deal equals the price. Because the rate moves steadily toward the price during the exchange, both strictly gain, and nobody trades away a last unit. The deal settles at the rounded-down geometric mean of the two limits, sugar deals are tried before spice deals, and a pair repeats until no deal remains or it reaches the configured limit. The test oracle finds the same prices by trying all of them, and checks both gains in floating point.

There is no market price. The ratio of traded spice to traded sugar is a volume-weighted average over neighbors who may disagree.
