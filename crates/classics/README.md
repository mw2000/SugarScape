# sugarscape-classics

Published models with known answers, apart from the economy of the engine. They share its random draws and
nothing of its rules. `ARCHITECTURE.md` (ADR 14) says why, and the notes in `models/` hold the comparison
with the literature.

- `Exchange`: people who meet in random pairs and exchange money, after Drăgulescu and Yakovenko, or bet
  part of the poorer one's money, the Yard-Sale model. Money is counted in whole units, bets and taxes are
  rounded down, and every tick checks that no unit appeared or vanished.
- `Segregation`: Schelling's checkerboard. People of two colors move when too few neighbors are like them.
