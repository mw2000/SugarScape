# Delivery gates

0. Audit the Python model, compare primary sources, record model decisions and benchmark protocol. Preserve the original in `legacy/`.
1. Build a scalar, integer, single-resource reference. Require conservation, deterministic conflicts, corruption rejection, snapshot continuation, differential runs and CLI replay before interpreting results.
2. Run paired, multi-seed trait and geography experiments. Require reproducible manifests, Parquet readback, uncertainty estimates and measured throughput before extending the economy.
3. Add funded births, living-heir settlement and two stocks. Gate barter on per-stock conservation and voluntary utility gains. Compare survival and inheritance against no-trade and no-bequest controls.
4. Separate cash from inventories. Reconcile auction settlements and public accounts before testing taxes and funded transfers.
5. Batch observations and actions through PyO3. Check Gymnasium and PettingZoo contracts before comparing learned policies to fixed controls.
6. Reconcile firms, payroll, capital, credit and defaults before running automation and collective governance experiments.
7. Compare layouts, sparse worlds, parallel and accelerator implementations against scalar histories. Require measured improvements with identical outcomes, including across worker counts.

Gates 0–7 are implemented. Gate 3 leaves out credit between relatives. Gate 4 leaves out public borrowing, public goods, several jurisdictions, and policies defined outside the engine; its only cost of trading is the sales tax. Gate 5 lets agents decide where to go, how much to value money, and what to demand on a sale, and governments their rates; bargaining, births and public investment are not decisions, and actions have no file format. Gate 6 gives firms simple rules and one owner each; they can set prices, open and close, but at most one per good opens in a tick, and none can merge or sell shares; one bank lends to them alone, nobody can deposit, and people can vote on one tax rate within a given institution but cannot invent one. Gate 7 compares layouts and thread counts against the scalar oracle and stored histories. It leaves out sparse worlds and accelerators, for the reasons in ADR 4 of [`ARCHITECTURE.md`](ARCHITECTURE.md), and stays far from the long-term target of 100 million agent-steps per second.

# A tool for researchers

The next gates turn the engine into something an economist can install, trust, and cite. Priorities, in order: correct and reproducible results, ease of use, speed, richer economies. Reinforcement learning stays supported and does not grow. Each gate leaves `main` working, and counts as passed only when its conditions hold there.

| Gate | Passed when | State |
| --- | --- | --- |
| 8. Researcher experience | A clean environment installs the package from source with numpy and pandas alone; Python runs, branches, changes, and compares economies and agrees with the command line; every notebook runs in CI; wheels build for Linux, macOS, and Windows. | Built, and checked on Linux and Windows. On macOS the arm64 wheel builds, and the checks have not run for lack of a runner. Not on PyPI, and the repository has no license, which only its owner can decide. |
| 9. Scientific foundations | Sugarscape by the book's rules, Schelling's segregation, and the Yard-Sale exchange each reproduce a quantitative result from the literature, with stated deviations; results are measured at several monetary scales and starting ages; every account and its rounding is documented. | Passed. Random exchange and Yard-Sale are reproduced. Schelling and Sugarscape by the book are reproduced in part: each matches some published numbers and misses others, see [`models/`](models/README.md). Starting ages and scales of money are measured, see [the notes](experiments/README.md), and ADR 15 of [`ARCHITECTURE.md`](ARCHITECTURE.md) accounts for rounding. |
| 10. Performance | One command reproduces a suite from a thousand to ten million founders on fixed and changing populations, with memory per agent; every optimization is measured against the commit before it; one workload is compared fairly with another framework. | Part exists from gate 7. |
| 11. Experiments | Typed interventions beyond taxes and shocks can hit a running world, nested branches replay, and Latin hypercubes, Morris screening and Sobol indices recover known answers; one command validates a study's files. | Passed. Nine interventions change a running world: policy, inheritance, regrowth, the limit on barter, productivity, automation, entry, the terms of lending, and the destruction of capital; a study refuses any other difference by name as structural, see ADR 17 of [`ARCHITECTURE.md`](ARCHITECTURE.md), which also measures that branches should copy worlds rather than share them. E2E replays four nested arms with and without a branch. Latin strata are exact, Morris screening recovers the slopes of a sum exactly, and 95% Sobol intervals cover the indices of Ishigami's function and Sobol's g-function 94.2% of the time for first order and 93.8% for total, see [`crates/metrics`](crates/metrics/README.md). `sugarscape validate` checks a study's files without simulating, and `sugarscape reproduce` runs it again. [Notebook 11](notebooks/11_sensitivity.ipynb) puts them to use. |
| 12. Economic depth | Each mechanism has an account, an oracle, a measured cost, and one study. First candidates, since they lift known artifacts: starting ages, household saving and deposits, more goods with intermediate inputs. | Under way. Deposits and saving are built (ADR 16, [`saving.toml`](experiments/README.md)). |
| 13. Empirical research | A calibration recovers parameters that generated its own data, and then fits public moments with others held out. | Open. |
| 14. Advanced execution | An accelerator or another layout beats the engine end to end on real hardware with identical histories, or the attempt is written up. | Open. Needs hardware with a GPU. |

## What limits the results today

These are the first work of gate 9, because every study inherits them:

- Money is counted in whole units, so prices stall near one when goods are plentiful. The competition study reaches this. Its main results survive 64 times the money, and `scales.toml` shows how to check another study.
- A limit sets how many firms open per tick. Raising it from one to 16 per good changes sizes and no sign.
- Free industries stay tiny until they take off, at a time that depends on demography. Comparing them at one tick mostly measures that time.
- Founders are of age zero unless an experiment sets `mixed_ages`, so generations rise and die in waves for hundreds of ticks. The results on inheritance, taxes, firms, and votes hold without that, except for the size of the gain from better technology. The world of the money studies mostly dies out when its founders are of mixed ages.
- Ties between equal cells used to fall to the lower index, which gave movement a direction. Random ties are now the default. They changed the studies of inequality and geography and left the main conclusions of the others, whose files keep the old rule.
- The dead leave every distribution.
