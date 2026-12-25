# Experiments

These results describe an artificial society with the rules in
[`ARCHITECTURE.md`](../ARCHITECTURE.md). They are not evidence about real
economies.

Every table shows the state after the last tick, 200 unless stated: the control mean, and the mean
paired difference with its 95% margin over seeds 1 to 30. Wealth statistics
cover survivors only, so read them beside the population. The margins are not
corrected for looking at several outcomes, and one horizon was examined. The
expectations were written down after the runs and are not preregistered.

## Inequality: `inequality.toml`

**Question.** Does inequality emerge among equally endowed agents, and how
much does variation in each trait add?

**Expectation.** The landscape alone creates inequality; varying sight or
metabolism adds to it.

**Design.** 400 agents start with 15 sugar on the two-peak map. The control
gives everyone vision 4 and metabolism 2. The other arms draw vision from 1 to
7, metabolism from 1 to 3, or both: the same means. Places and conflict
priorities are the same in every arm of a seed.

| Arm | Survivors | Gini | Theil |
| --- | ---: | ---: | ---: |
| homogeneous | 170.8 | 0.364 | 0.222 |
| vision | -20.2 ± 2.7 | -0.019 ± 0.010 | -0.026 ± 0.010 |
| metabolism | +30.6 ± 2.8 | +0.026 ± 0.010 | +0.086 ± 0.011 |
| both | +14.6 ± 3.5 | -0.003 ± 0.010 | +0.038 ± 0.012 |

**Result.** Identical agents reach a Gini of 0.36 from place and competition
alone. Varying metabolism raises both measures. Varying vision lowers them,
against the expectation, while fewer agents survive. That fits short-sighted
agents starving and leaving the sample, but this design does not test it. With
both, the Gini shows no clear change while the Theil index rises, so the answer
depends on the measure.

## Geography: `geography.toml`

**Question.** Does clustering the same land into peaks matter?

**Expectation.** Clusters raise inequality, because sight is short.

**Design.** Homogeneous agents. The control shuffles the cells of the two-peak
map, so both arms hold the same set of capacities and differ only in
arrangement.

| Arm | Survivors | Gini | Mean wealth |
| --- | ---: | ---: | ---: |
| scattered | 335.5 | 0.250 | 33.2 |
| peaks | -164.7 ± 2.8 | +0.114 ± 0.007 | +0.7 ± 0.7 |

**Result.** Clustering halves the number of survivors and raises the Gini by
0.11, while mean wealth among survivors barely moves. The design does not
follow individuals, so it says nothing about mobility.

## Drought: `drought.toml`

**Question.** What does a temporary drought do to a settled economy?

**Expectation.** Agents with little stored sugar die.

**Design.** Default agents. Each seed runs once to tick 100; then one copy
continues and the other loses all standing sugar before regrowth for ten
ticks. Outcomes are read 90 ticks after the drought ends.

| Arm | Survivors | Gini | Mean wealth |
| --- | ---: | ---: | ---: |
| undisturbed | 154.7 | 0.378 | 151.7 |
| drought | -6.5 ± 0.9 | -0.006 ± 0.004 | -2.9 ± 1.1 |

**Result.** About 4% of the population is lost and stays lost, since nobody is
born. The Gini falls slightly, which should not be read as an improvement: the
dead are no longer counted.

## Scarcity: `scarcity.toml`

A sweep of population by regrowth over seeds 1 to 10, as an example of
`sugarscape sweep`. The arm that repeats the base configuration differs from it
by exactly zero, which checks the pairing.

## Trade: `trade.toml`

**Question.** Does voluntary barter help agents who need two goods that grow in
different places?

**Expectation.** More agents survive, and the average survivor is better off.

**Design.** 400 agents each need sugar and spice, both drawn from 1 to 4 a
tick; the goods peak in opposite corners. In one arm nobody trades. In the
other, neighbors barter up to 16 times a tick. Both sides gain from every deal
by construction, so the question is what happens to the whole. Welfare is the
metabolism-weighted geometric mean of an agent's two stocks.

| Arm | Survivors | Gini | Mean wealth | Mean welfare |
| --- | ---: | ---: | ---: | ---: |
| autarky | 88.6 | 0.314 | 268.0 | 132.1 |
| barter | +15.0 ± 1.5 | +0.049 ± 0.009 | -33.1 ± 4.4 | -11.8 ± 2.3 |

**Result.** Barter raises survival by 17%. The average survivor holds less and
has lower welfare, against the expectation, and wealth is less equal. That fits
trade keeping alive poorer agents who would otherwise have left the sample and
who now share the harvest, but this design does not test it.
Over a whole run, 0.91 to 1.22 units of spice changed hands per unit of sugar,
depending on the seed, with a mean of 1.05. A rate near one is what two goods
with mirrored maps and equal needs should give.

## Inheritance: `inheritance.toml`

**Question.** Does passing on estates concentrate wealth and tie children to
their parents' fortunes?

**Expectation.** Both.

**Design.** One good, lifespans of 60 to 100, children between ages 12 and 50,
500 ticks. In one arm estates are destroyed; in the other living children share
them. Persistence is the rank correlation between an agent's wealth and what
its parents held at its birth.

| Arm | Survivors | Gini | Mean wealth | Persistence |
| --- | ---: | ---: | ---: | ---: |
| destroyed | 1,076.4 | 0.150 | 15.5 | 0.03 |
| inherited | +382.0 ± 11.8 | +0.192 ± 0.019 | +5.5 ± 0.9 | +0.06 ± 0.02 |

**Result.** Inheritance more than doubles the Gini while median wealth stays
the same, so the difference is at the top. It also feeds a larger population:
the control destroys estates, which is a loss of goods as well as a rule about
who gets them, and the design does not separate the two. Persistence rises only
slightly. It is weak in both arms, changes sign during the first few hundred
ticks, and is not adjusted for age, so this is thin evidence about mobility.
