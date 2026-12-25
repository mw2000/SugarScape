# Architecture

`crates/engine` is the economy, a pure transition over integers. `crates/metrics` observes it. `crates/learning` lets outside policies play batches of worlds, and `crates/python` hands them to Python. `crates/experiments` owns files, threads, clocks and the tracing subscriber, and `bin/sugarscape` starts it. `crates/dst`, `crates/fuzz` and `crates/e2e` attack all of these. The decisions below describe model version 3.

## Why start again?

In `legacy/main.py` the constructor receives one draw per trait for the entire cohort. The simulation loop calls the same instance repeatedly. In `sugarscape.py`, CSV identity is the current list index, births ignore the birth flag and can follow a failed survival check. `Agent()` lives at most ten years, below the minimum parental age of twenty. The children list retains dead objects and only age deaths trigger transfers. `agent.py` creates food from independent draws multiplied by vision and adds UBI without debiting any account. There is no position, rival stock or action interface. These are code-path findings, not estimates of bias.

## ADR 1: the order of a tick

Use contiguous row-major cells and living agents sorted by identity. Identities count up and are never reused. Founders get distinct cells, independent traits, age zero and the same endowment of each good and of money; cells start full. Sugar has terraces around two maxima. Spice, when configured, has them in the other two corners. The scattered map shuffles each good's capacities, so the two maps differ only in arrangement. Every mechanism after step 4 is off by default. Each tick:

1. **Renew.** Remove up to the shock amount of each good per cell, then grow to the local cap at the configured rate.
2. **Propose.** From the same occupancy image, choose among home and vacant cells along four cardinal rays. Maximize value, then minimize distance, then row-major index. With one good, value is sugar. With two, it is `m1 * w2 * sugar + m2 * w1 * spice` for metabolisms `m` and holdings `w`: units weighted by the agent's marginal rate of substitution. An agent with a path of its own takes that instead, as in ADR 8. Occupants do not block sight. Bounded edges stop a ray; toroidal edges wrap.
3. **Move.** The highest seeded priority wins each destination (larger ID breaks ties). Losers stay. No swaps or fallback search. This avoids order-dependent access to vacated land; index ties introduce a directional bias.
4. **Live.** Harvest everything on the cell and eat up to metabolism. Agents left without any one good, or as old as their lifespan, die and leave the map.
5. **Bequeath.** With inheritance, split each estate, good by good, equally among the children still alive after step 4; leftover units go to the eldest, one each. Without inheritance or heirs, destroy it. Cash with heirs pays the estate tax and is then split the same way; cash without heirs falls to the treasury, or is lost where there is no government.
6. **Trade.** Every pair of agents on adjacent cells bargains once, as in ADR 5.
7. **Breed.** In descending order of a seeded draw, each agent of fertile age holding more than one endowment of every good pairs with the eligible adjacent agent of the highest draw. Their child takes the free cell next to either of them with the most goods, then the lowest index; without one there is no birth. The parents pay the child's endowment, half each, the proposer the odd unit. The child takes each trait from either parent by a fair draw. Nobody has two children in a tick. There are no sexes. Newborns have no cash.
8. **Exchange.** Auction sugar, then spice, against money among all agents, as in ADR 6. Repeat until a round sells nothing or the configured number of rounds is reached.
9. **Govern.** When the number of the new tick is a multiple of the period, assess taxes and pay transfers, as in ADR 7.
10. **Audit.** For each good, reconcile land (opening + regrown = closing + destroyed + harvested) and hands (opening + harvested = closing + consumed + expired) separately. Inheritance, trade, sales and endowments are transfers within hands, so any leak in them fails the second equation. Reconcile money the same way: agents (opening + transferred = closing + taxes + escheated + lost) and treasury (opening + taxes + escheated + issued = closing + transferred).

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

Barter has no market price. The ratio of traded spice to traded sugar is a volume-weighted average over neighbors who may disagree.

## ADR 6: a call auction, open to all

Money is a separate stock of whole units, not a good on the land. It enters the same preferences as a good with metabolism `thrift`, because agents who live by eating need some reason to hold it. This stands in for the motive to save; it does not explain it, and it pins the price level to the amount of money per head.

Each auction trades at most one unit per agent. Everyone submits the highest price they would pay and the lowest they would accept, both computed as in ADR 5 at the rate after the deal, so a sale at any price between the two leaves both sides strictly better off. Orders are truthful by rule, not by strategy. A buyer's limit already covers the sales tax. The highest bids meet the lowest asks while they cross; equal prices go to the higher seeded draw. Nobody can match themselves, because an agent's bid is always below its own ask.

`uniform` settles every pair at one price, the middle of the interval at which exactly the matched orders want to trade. `discriminatory` settles each pair at its own midpoint. The auction is global: unlike barter, it ignores distance and delivers at once. That is the strongest assumption in the model, and it is why a market is a separate setting. Costs of trading exist only as a sales tax.

The oracle finds each limit by bisecting on willingness, lists every clearing price, and checks both gains in floating point.

## ADR 7: public accounts

A government owns one account, the treasury, and can spend only what is in it. Its sources are taxes, cash without heirs, and money it creates up to `mint` per period; its only use is transfers. It cannot borrow, buy goods, or employ anyone, and there is one government per world.

At each assessment every agent first pays income tax on its auction revenue since the last one, by marginal brackets, then wealth tax on the cash left. Sales tax and estate tax are collected as they arise. Income is revenue, not profit, and harvests, barter, transfers and bequests are not income. Taxes round down to whole units. Tax beyond an agent's cash is forgiven and reported as `uncollected`, so no one owes money.

The promise is `transfer` per person, to everyone or to those with less cash than `below`. Money is created only if the treasury falls short of the promise. If the funds are still too small, everybody's payment is cut alike, the gap is reported as `shortfall`, and the indivisible remainder stays in the treasury. An unfunded basic income therefore cannot occur, unlike in the Python model.

## ADR 8: decisions from outside

A tick accepts either no actions or one per living agent. An action can name a path, a thrift, a markup, or any part of these; what it leaves open follows the rules above, so a mixed population needs no second code path and no actions at all give the same history as before. Everything else stays involuntary: agents eat, bargain, bid and have children by rule. A thrift is this tick's weight of money in ADR 6, so it is a savings decision that cannot break an account. A markup raises the agent's lowest acceptable price by a share of it, rounded up, so a sale still leaves the seller better off. The rule sells at any acceptable price and ignores the income tax on it; the markup is what lets an agent respond.

Path 0 stays home. Path `1 + 4 * (distance - 1) + direction` leads along a ray, with directions west, east, north and south, so a number means the same for agents with different sight. An agent may name any free cell it sees. It still loses the cell to a claimant with a higher draw, and then stays. The engine refuses a whole tick for one illegal action and leaves the state unchanged. The batch above it turns a closed path into staying home, because the checkers of Gymnasium and PettingZoo sample without a mask.

`enact` replaces a government's policy between ticks. The period and the mint are fixed when the world is founded: they are the budget rules a planner works under, and the bound on money in a snapshot depends on them. The policy in force is part of the state.

Actions are not stored in a snapshot, and there is no file format for them. A learned run is reproduced by its policy and seeds, not by `replay`. Python exchanges whole tables with Rust, never single agents. Threads take whole worlds, as in ADR 3.
