# Published models

**Four models from the literature, run against answers that somebody else derived or reported.** They test
the random draws, the rounding, and the statistics that the economy also uses, and they are small enough to
learn from. They do not validate the economy's own rules.

```sh
target/release/sugarscape classic models/yard-sale.toml
```

```python
import sugarscape as ss

ss.gini(ss.Exchange(people=10_000, money=1_000, seed=1).run(1_000).money)
ss.Segregation(rows=13, columns=16, people=138, demand=1 / 2, seed=1).run().like
ss.gini(ss.Sugarscape(seed=1).run(500).wealth)
```

Tables give means over worlds with 95% margins, from the seeds in each file. All of them belong to the
commit that last changed this page.

## Random exchange: `random-exchange.toml`

**Source.** [Drăgulescu and Yakovenko (2000)](https://doi.org/10.1007/s100510070114).

**Rules.** *N* people hold *m* units of money each. Every tick all of them meet in random pairs. A pair pools its
money, and the first of them gets any whole amount from nothing to all of it, with equal chances. Everyone starts
equal. There is no debt, and no money enters or leaves.

**Expected.** Pooling makes every division of the money equally likely in the long run. For many people, each one's
money is then geometric, the version in whole units of the exponential law in the paper. Its Gini coefficient is
(1 + m) / (1 + 2m), which tends to 1/2, and 1 / (1 + m) of the people have nothing.

| Mean | Gini | Theory | Penniless | Theory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 0.6666 ± 0.0003 | 0.6667 | 0.5000 ± 0.0003 | 0.5000 |
| 10 | 0.5238 ± 0.0003 | 0.5238 | 0.0910 ± 0.0002 | 0.0909 |
| 1,000 | 0.5002 ± 0.0003 | 0.5002 | 0.0010 ± 0.0000 | 0.0010 |

**Status: reproduced.** E2E also checks three people with six units against a list of all 28 divisions.
**Deviation.** The paper lets one pair trade at a time; here everybody trades once per tick, which leads to the
same distribution and only changes the clock.

## Yard-Sale exchange: `yard-sale.toml`

**Sources.** Chakraborti (2002) for the bet; [Boghosian and coauthors](https://arxiv.org/abs/1511.00770) for the tax
and the theory.

**Rules.** A pair bets a share β of the poorer one's money on a fair coin. Then everyone pays a share χ of
their money, and the sum is paid out in equal parts. Bets and payments are rounded down to whole units, and what
does not divide evenly waits in a pot.

**Expected.** Without a tax the Gini coefficient tends to 1, although every bet is fair. With one, the long-run
distribution depends only on τ = χ / β² when bets are small and people many. `yard_sale_theory.py` solves the
paper's equation 53 for it without any simulation.

| τ | Simulated Gini | Equation | The paper's fitted formula |
| ---: | ---: | ---: | ---: |
| 0.2 | 0.5116 ± 0.0005 | 0.5120 | 0.5236 |
| 1 | 0.2981 ± 0.0002 | 0.2984 | 0.2969 |
| 5 | 0.1541 ± 0.0001 | 0.1543 | 0.1396 |

**Status: reproduced, against the equation.** What gap remains comes from bets that are
not infinitely small: at τ = 5, bets of 4%, 2% and 1% give 0.1535, 0.1541 and 0.1542, each ± 0.0001. (For the first
and last use `stake = 400, tax = 8000` and `stake = 100, tax = 500`, with 10,000,000 units for the last.) The formula that the paper fits to its own numerical solution, 1 / (1 + 2.3682
τ^0.5943), misses both the equation as solved here and the simulation by up to 0.015 in this table. Use the equation.

## How fine must money be? `coarse-money.toml`

The same model at τ = 1 with 2,000 people and different amounts of money, so that rounding matters more or less.
The theory says 0.2984.

| Units per person | 10 | 100 | 1,000 | 10,000 | 100,000 | 1,000,000 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Gini | 0.0000 | 0.4576 | 0.4376 | 0.2976 | 0.2981 | 0.2981 |

Margins are at most 0.0007.

**Coarse money makes its own inequality, and no money at all moves if it is coarse enough.** With 10 units a bet of
2% rounds to nothing. With 100 or 1,000 the tax of 0.04% rounds to nothing for most people, so
little is redistributed. The rule of thumb for any mechanism here: the smallest payment that matters has to
be many units. In the economy, founders have up to 262,144 units, but prices can fall to one, and results at such
prices are not reliable. Repeating the economy's studies at several scales of money is open.

## Segregation: `segregation.toml`

**Source.** [Schelling (1971)](https://doi.org/10.1080/0022250X.1971.9989794), pages 154 to 159.

**Rules.** 138 people of two colors live at random places on a board of 13 by 16 with edges, and a third of the cells is
empty. Whoever has too few neighbors of their own color among the eight around them moves to the nearest
empty cell that satisfies them, by steps along rows and columns. This goes on until nobody moves. A demand for
*half* means at least that share of the neighbors. The demand for *a third* is Schelling's: one of up to four
neighbors, two of five or more.

**Expected.** Schelling reports upwards of four like neighbors per unlike one for demands of a half, and under 1.5
for about a third. On the board he shows for a half, five sixths of the zeros' neighbors and four fifths of the
stars' are alike, and about 40% of the people have no unlike neighbors.

| Demand | Like neighbors | Per unlike one | No unlike neighbors |
| --- | ---: | ---: | ---: |
| none | 49.7% ± 0.2 | 1.0 | 6.3% ± 0.2 |
| a third | 57.3% ± 0.2 | 1.3 | 13.5% ± 0.3 |
| a half | 77.5% ± 0.1 | 3.4 | 38.6% ± 0.4 |

**Status: reproduced in part.** A third gives mild and a half gives striking segregation, below the reported
1.5 and near the reported 40%. The four to one is not typical: over seeds 1 to 1,000 only 14.5% of the boards reach it, and 90%
lie between 2.8 and 4.4. Schelling worked by hand and warned that his samples were small. **Deviations.** People
take turns in a new random order each round, where he used "some order", and equally near cells are chosen by index.

The other two arms move people to random empty cells, as computer versions often do. The same demand for a third then ends
at 63.2% ± 0.3 instead of 57.3%, so the rule of movement matters. With the demand of 30% and about the size and density
of the [NetLogo model](https://ccl.northwestern.edu/netlogo/models/Segregation), 75.7% ± 0.1 of neighbors are alike;
its page says 70% on average. Its people wander until they meet a free cell and ours jump, so this is a
comparison and not a reproduction.

`segregation-mesa.toml` and `segregation_mesa.py` hold the boards and rules of the
[comparison of speed with Mesa](../README.md#against-mesa).

## Sugarscape by the book: `sugarscape.toml`

**Sources.** Epstein and Axtell, *Growing Artificial Societies* (1996), Chapter II, pages 21 to 38, and the
[reconstruction by Izquierdo and coauthors](https://jasss.soc.surrey.ac.uk/12/1/6/appendixB/EpsteinAxtell1996.html)
(JASSS 12(1)6, appendix B), which states the rules, parameters, and order of events.

This is not the economy of the engine. The engine moves everybody at once from the same picture of the land
and does not replace the dead. The book moves people one after another, so that each
sees where the earlier ones went, and replaces the dead at once. That is another schedule, not another setting.

**Land.** A torus of 50 by 50 cells. Cell *x* has a capacity *c(x)* from 0 to 4 and a level *s(x)*, both whole
units of sugar. Capacities follow a formula that approximates the book's Figure II-1. There are two peaks, at row
9.5 and column 38.5 and at row 33.5 and column 14.5, counted from 0 in the northwest corner. A cell holds 4 within 6
cells of the nearer peak, 3 within 11, 2 within 16, 1 within 24, and nothing beyond. Distances are straight lines and
do not continue around the torus. The peaks and radii were chosen by comparing shapes with Figure 1 of the
reconstruction, before any run on this map: 229 of 2,500 cells differ from a reading of that figure, each by one
unit. The map of the NetLogo and Mesa models differs from the same reading on 244 cells. The land starts full.

**People.** Each has a vision *v* in cells, a metabolism *m* in sugar per move, wealth *w* in sugar, an age in
moves, and under rule R a lifespan *L* in moves. Traits and endowments are whole numbers drawn independently and
uniformly from inclusive ranges. Each cell holds at most one person.

**A tick.**

1. **G.** Every cell grows: *s(x)* ← min(*s(x)* + α, *c(x)*).
2. **M.** Everybody moves once, in a new random order. Somebody at *x* considers *x* itself and the free cells
   within *v* steps north, south, east, and west, around the torus. Of those with the most sugar, they take the
   nearest, and one of the equally near at random. They move there, take all its sugar *h*, and set
   *w* ← *w* + *h* − *m* and age ← age + 1. If *w* ≤ 0 they starve; if age = *L* they die of age; either way
   they leave the land at once, and their sugar with them.
3. **R.** If lifespans are set, each of the dead, in the order of their deaths, is replaced by a newcomer of age
   zero with new traits and endowment, on a free cell chosen at random. Newcomers move from the next tick.
   Without lifespans nobody dies of age and nobody is replaced.

Because a cell is freed only when its sugar has just been taken, nobody later in the tick would prefer it to the
cell they stand on, so freeing it at once or at the end of the tick gives the same history.

| Setting | Meaning | Unit | Figure II-4 | Animation II-4 |
| --- | --- | --- | --- | --- |
| `people` | founders | people | 400 | 250 |
| `vision` | range of *v* | cells | 1 to 6 | 1 to 6 |
| `metabolism` | range of *m* | sugar per move | 1 to 4 | 1 to 4 |
| `endowment` | range of initial *w* | sugar | 5 to 25, assumed | 5 to 25 |
| `lifespan` | range of *L*; none turns R off | moves | none | 60 to 100 |
| `growback` | α; 4 restores every cell at once | sugar per tick | 1 | 1 |

**Randomness.** Every draw is a pure function of the seed, the tick, and a number within it: founders' cells are a
shuffle of all cells; each founder's or newcomer's traits are keyed by tick and arrival; the order of moves by
tick; the choice among equals by tick and turn. One seed gives one history on any machine and number of threads.

**Observed.** The table gives the number of the living, the Gini coefficient of their sugar, and their mean vision
and metabolism, at tick 500 over seeds 1 to 1,000. The book reports single runs, so the comparison is with how
single runs spread as well as with their mean.

| | Book, one run | Mean of 1,000 | 90% of single runs | Single runs at or beyond the book |
| --- | ---: | ---: | ---: | ---: |
| Carrying capacity, people | about 224 | 227.2 ± 0.5 | 215 to 240 | 37.5% |
| Mean metabolism, from 2.5 | 1.8 | 1.811 ± 0.003 | 1.731 to 1.897 | 42.7% |
| Mean vision, from 3.5 | 4.1 | 3.864 ± 0.007 | 3.685 to 4.051 | 1.9% |
| Gini at the start | about 0.230 | 0.2324 | | |
| Gini under rule R | 0.503 | 0.4810 ± 0.0009 | 0.457 to 0.504 | 5.8% |

The population falls fast and then slowly: 237.5 at tick 50, 233.2 at 100, 227.2 at 500 over 1,000 seeds, and 224.9
and 224.3 at ticks 1,000 and 2,000 over seeds 1 to 100. Under rule R the Gini coefficient rises from 0.232 to 0.398
by tick 50 and overshoots to 0.498 at tick 100, when the founders, all born at once, die of age together. It then
stays between 0.475 and 0.483 at ticks 200, 500, 1,000 and 2,000. Between ticks 500 and 1,000, 42% of deaths are by
starvation, and the mean age at death is 52.1; the book notes that it would be 80 if few starved. Those three
series come from the Python package, not from the file.

**Status: reproduced in part.** The carrying capacity, the fall in metabolism, the starting Gini coefficient, and
its rise to a level that then holds are reproduced. Mean vision rises but not to 4.1, which only 19 of 1,000 runs
reach, and the Gini coefficient settles about 0.02 below the book's run, which 58 of 1,000 runs reach at tick 500.

**Deviations and assumptions.** The map is an approximation, as above. The book does not state the endowments of the
run of 400; this file assumes those of the run of 250, and richer founders change the carrying capacity: 237.3 ± 0.5
with 50 to 100 units. Ties, the inclusion of one's own cell, death at zero, and the order of events follow the
reconstruction, where the book's text is less specific. Lifespans count moves, so a lifespan of 60 is 60 moves. The
book does not say when its Gini coefficient of 0.503 was read.

Changing the map or the rules in the code shows which choices matter, on seeds 1 to 100 at tick 500 for the carrying capacity
and seeds 1 to 50 over ticks 500 to 3,000 for the Gini coefficient. The model here gives 226.3 ± 1.3 people, a mean
vision of 3.86 and a Gini coefficient of 0.4815 ± 0.0005. The map as read from the figure gave 229.9 ± 1.4, 3.84
and 0.4794 ± 0.0006 (commit `8213f1a`). The NetLogo map gives 227.8 ± 1.4, 3.84 and
0.4788 ± 0.0005. Surviving with exactly nothing gives 226.7 ± 1.3, 3.86 and 0.4864 ± 0.0005. Moving away from one's own
cell whenever a free one is in sight gives 230.7 ± 1.2, 3.83 and 0.4716 ± 0.0006. Founders' endowments of 0, 25 to
50, and 50 to 100 units give mean visions of 3.84, 3.85 and 3.83. None of these explains the book's vision of 4.1.

**Validation.** DST replays every tick of small, extreme colonies, from one person to a full board, against a
restatement of rules G, M, and R that shares no code with the model, and checks the account of sugar: what is on the
land and held equals the capacity plus what grew back and was endowed, less what was eaten and what died with the
old. Planted bugs were caught: taking the farthest of equally rich cells, seeing one cell short, surviving with
nothing, growing past capacity, living one move too long, newcomers starting at age one, occupied cells being
chosen, and harvests that do not match the land. DST checks that every choice is allowed, not that choices are
random, so the Python checks compute the map a second time and test that endowments are uniform, that newcomers land
in each quarter of the land equally often, and that ties are split evenly; landing everyone on the first free cell
and always taking the first of equals both fail them. Fuzzing feeds settings at their limits and requires that
exactly those within the limits are accepted. E2E runs both studies with the program and compares them with the
book's numbers.

**Limits.** Only Chapter II's rules G, M, and R. Seasons, pollution, sex, culture, combat, trade, and disease are not
here, so later chapters cannot be reproduced. The map is not the authors' own. Sugar is
counted in whole units, as in the book.

