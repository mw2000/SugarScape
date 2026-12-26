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
