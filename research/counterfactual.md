# Branching a running economy

**A branched study should copy whole worlds and run them on separate threads.** Parallel discrete-event simulation splits one model into processes that wait for each other or roll back. Simulation cloning shares state and work between scenarios until they differ. Both pay off when parts of a model rarely talk to each other. A Sugarscape tick touches every cell, and its auctions, bank, and treasury join every agent once a tick. These notes review the two literatures before Milestone 11 builds on them, and end with what to measure first.

## Parallel discrete-event simulation needs lookahead or rollback

The field splits a model into logical processes that exchange timestamped events, and asks how each can advance without processing an event out of order. [Fujimoto's survey (1990)](https://doi.org/10.1145/84537.84545) sets out the two answers.

- **Conservative.** A process handles an event only when no earlier one can still arrive. Chandy and Misra ([1979](https://doi.org/10.1109/TSE.1979.230182)) and Bryant (1977) avoid deadlock with null messages, which promise that nothing will come before some time. The promise is the *lookahead*, and the method is as fast as the lookahead is long.
- **Optimistic.** Jefferson's [Time Warp (1985)](https://doi.org/10.1145/3916.3988) lets every process run ahead and undoes its work when a late event arrives. Undoing needs saved state, or reverse computation, in which each event handler has an inverse ([Carothers, Perumalla and Fujimoto, 1999](https://doi.org/10.1145/347823.347828)). [ROSS](https://doi.org/10.1016/S0743-7315(02)00004-7) is built on the second.

A Sugarscape tick has no lookahead: what anyone does in tick `t + 1` can depend on a price set by everybody in tick `t`. Every agent bids in every auction round, so a process per region would roll back on every tick. The engine therefore uses the simplest scheme, a barrier per phase within one tick (ADR 3), and gets its parallel speed from separate worlds. Event-driven ticks remain listed as not tried in ADR 4; a model without a market, such as Schelling's, would be the place to try them.

## Cloning shares a past until the futures differ

Hybinette and Fujimoto ([1997](https://www.informs-sim.org/wsc97papers/0444.PDF), [2001](https://doi.org/10.1145/508366.508370)) clone a running parallel simulation at a *decision point* to explore several futures at once. *Virtual logical processes* let clones share every process their decision has not yet reached, so work done before a difference propagates is done once. Chen, Turner, Cai and others ([2004](https://informs-sim.org/wsc04papers/046.pdf), [2006](https://doi.org/10.1145/1113316.1113318)) clone only the federates a decision affects and check each incoming event to find out when a shared one must split. Merging recombines clones whose states converge again ([PADS 2005](https://doi.org/10.1109/PADS.2005.10)). Granular cloning shares state down to single variables, tagging each with the set of runs it belongs to ([Crittenden, Fujimoto, Lu and Pecher, 2018](https://doi.org/10.1145/3200921.3200927)). CloneX does the same for time-stepped grid models on up to 1,024 GPUs and reports more than a hundredfold speedup over replicated runs of heat diffusion, forest fire and epidemic models ([Yoginath and Perumalla, 2018](https://doi.org/10.1145/3158669)).

All of them gain to the degree that a difference stays local. Their benchmarks are models in which an intervention spreads from one site to its neighbors. In Sugarscape a tax, a transfer, or a change of interest reaches every agent with money at the next assessment, and every agent's prices at the next auction. Even a change to one region moves the price everyone pays. So we expect the two branches to differ almost everywhere within a few ticks, and structural sharing to save memory only briefly.

## Reusing a baseline's events fails once runs differ

*Updateable simulation* ([Ferenci, Fujimoto, Ammar, Perumalla and Riley, 2002](https://dl.acm.org/doi/10.1145/564062.564080)) logs a baseline run and replays the stretches of it that a later run would repeat. When the runs diverge, nothing can be reused. Staged simulation and memoization cache the results of events for the same purpose. These methods suit a parameter that changes few events; Sugarscape's changes touch the auctions, which run every tick.

## Common random numbers come from keyed draws

A paired counterfactual is informative when both branches meet the same luck. Counter-based generators make this the default ([Salmon and others, 2011](https://doi.org/10.1145/2063384.2063405)): a draw is a function of the seed, the tick, an entity, and a purpose, so a death in one branch does not shift a draw of anyone else (ADR 2). Common random numbers lower the variance of a difference only when the branches respond in the same direction ([Glasserman and Yao, 1992](https://doi.org/10.1287/mnsc.38.6.884)); `compare` reports the paired interval, so a reader sees whether they did.

## What this decides

1. Fork by copying the whole `Simulation`, and run arms on separate threads, as the study runner already does.
2. Measure fork latency, memory, and how fast two branches diverge, cell by cell and agent by agent, before building copy-on-write or sparse differences. If most of the state differs after a few ticks, sharing buys nothing a researcher would notice.
3. Treat a nested branch as a tree of interventions. Arms that agree on every intervention up to a tick share their past up to it, and replay from tick zero checks that sharing changed nothing.
4. Leave parallel discrete-event simulation for models without a global market, and revisit it only with a measurement of how often such a model would roll back.
