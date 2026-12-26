# Published models

**Three models from the literature, run against answers that somebody else derived or reported.** They test
the random draws, the rounding, and the statistics that the economy also uses, and they are small enough to
learn from. They do not validate the economy's own rules.

```sh
target/release/sugarscape classic models/yard-sale.toml
```

```python
import sugarscape as ss

ss.gini(ss.Exchange(people=10_000, money=1_000, seed=1).run(1_000).money)
ss.Segregation(rows=13, columns=16, people=138, demand=1 / 2, seed=1).run().like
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
