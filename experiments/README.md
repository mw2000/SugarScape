# Experiments

These results describe an artificial society with the rules in
[`ARCHITECTURE.md`](../ARCHITECTURE.md). They are not evidence about real
economies.

Every table shows the state after the last tick, 200 unless stated: the control mean, and the mean
paired difference with its 95% margin, over seeds 1 to 30 unless stated. Wealth statistics
cover survivors only, so read them beside the population. The margins are not
corrected for looking at several outcomes, and one horizon was examined unless
stated. The expectations were written down after the runs and are not
preregistered.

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

## Basic income: `ubi.toml`

**Question.** What changes when a basic income is funded by a larger income
tax?

**Expectation.** Cash and goods spread more equally, and output falls little,
because agents do not choose how much to work.

**Design.** The world of the inheritance study with two goods, 100,000 units of
money per founder, no barter, and an auction. Every 10 ticks the treasury pays
out all it has, equally per head; the arms differ in the flat tax on auction
revenue. The control has no tax but still pays out the cash of agents who die
without children. 500 ticks.

| Arm | Survivors | Gini, goods | Gini, cash | Extinct |
| --- | ---: | ---: | ---: | ---: |
| untaxed | 1,291.1 | 0.316 | 0.307 | 0 of 30 |
| 10% | -8.5 ± 18.9 | +0.016 ± 0.017 | +0.019 ± 0.016 | 0 of 30 |
| 25% | +12.2 ± 20.3 | +0.013 ± 0.010 | +0.024 ± 0.010 | 0 of 30 |
| 50% | -90.7 ± 95.0 | +0.039 ± 0.019 | +0.055 ± 0.017 | 1 of 30 |

**Result.** The tax makes cash less equal, against the expectation, although
all of it is paid back equally. Goods do not become more equal either. The
population at tick 500 shows no clear change, and neither do harvests or
welfare. The extinct seed is missing from the Gini rows of the last arm.

The likely reason is who earns at auction. In the control at tick 499, the
fifth of agents with the least cash took 66% of the revenue of the last nine
ticks, and the fifth with the most took 11%. The old hold cash (rank
correlation with age 0.81) and buy; the young arrive without any and sell. A
tax on revenue therefore falls mostly on the cash-poor. This is consistent with
the result but does not prove it: no arm taxes the same amount from someone
else.

Two other facts limit the reading. Estates without heirs supply most of the
money: 2.1 million units per payment in every arm after tick 250, against 0.3,
0.8 and 1.5 million from the tax. And the end hides a bottleneck. When the
founders die, around tick 100, the untaxed population is down to 121; there the
tax costs 6 ± 12, 27 ± 11 and 65 ± 12 agents. Survivors regrow to what the land
carries, unless they die out first.

## Funding: `funding.toml`

**Question.** Does it matter how the same promised basic income is paid for?

**Expectation.** Taxing cash equalizes it, taxing sales shrinks the market, and
creating money raises prices.

**Design.** As above, but every treasury promises 2,000 units per head every 10
ticks. The control has only heirless estates and falls 13% short after tick
250. The others add an income tax of 10%; brackets of 25% above 5,000 and 50%
above 10,000; a sales tax of 10%; a wealth tax of 1% per period; or new money
for whatever is missing. Rates were chosen on seeds 101 to 106 to cover nearly
all of the promise and leave little in the treasury at tick 500.

Survivors, cash Gini and harvest are read at tick 500. The sugar price and
sugar sold per tick are means over ticks 251 to 500.

| Arm | Survivors | Gini, cash | Harvest | Sugar price | Sugar sold |
| --- | ---: | ---: | ---: | ---: | ---: |
| estates | 1,302.5 | 0.307 | 2,777 | 497 | 311 |
| income | -14.2 ± 20.6 | +0.006 ± 0.011 | -19 ± 24 | -28 ± 12 | -2 ± 5 |
| progressive | -16.5 ± 18.2 | +0.009 ± 0.009 | -24 ± 20 | -44 ± 17 | -4 ± 5 |
| sales | -25.1 ± 15.6 | +0.004 ± 0.009 | -40 ± 21 | -38 ± 13 | -33 ± 4 |
| wealth | -13.0 ± 18.1 | -0.011 ± 0.010 | -15 ± 22 | -31 ± 16 | -2 ± 5 |
| issuance | -12.5 ± 17.7 | -0.002 ± 0.004 | -11 ± 20 | +31 ± 9 | -1 ± 2 |

**Result.** The source matters less than expected. The sales tax is the only
one that clearly reduces trade, by 11%, and it also costs some output and
survivors. The wealth tax lowers the cash Gini slightly. Issuance adds 15% to
the stock of money and 6% to the price of sugar. The other differences in
survivors and inequality are within or near their margins. With 25 comparisons
in the table, one or two would leave them by chance.

The lower prices of the taxed arms do not show an effect of the taxes
themselves. The balance is met only at the end: over ticks 251 to 500 the
treasury held 6% of all money in the control and 10% to 18% in the taxed arms,
and in every arm but sales the price moved about in step with the money left in
hands. A tax that matched the promise every period could differ. Agents cannot
react to a tax by working less, hiding income, or saving differently, which is
where real funding sources differ most.

## A learned forager: `crates/python/examples/forage.py`

**Question.** Can reinforcement learning match the built-in rule for moving?

**Expectation.** Yes, and it may do better, because the rule looks one tick
ahead.

**Design.** One founder among 143 rule-followers on a 30 by 30 map with two
goods learns with masked PPO for 1.6 million steps, one training seed. Its
reward is the logarithm of its welfare per tick. The table shows the sum over
200 ticks on 400 worlds that were not used in training or in choosing the
setup, and paired differences from the rule with 95% margins.

| Policy | Lifetime utility | Against the rule |
| --- | ---: | ---: |
| built-in rule | 243.8 | |
| stay home | 30.4 | -213.4 ± 31.6 |
| random open path | 55.1 | -188.7 ± 29.6 |
| masked PPO | 264.8 | +21.0 ± 15.5 |

**Result.** The learned forager beats the rule by 9%. An earlier setup, plain
PPO for 1 million steps with a smaller network, unscaled inputs, and no mask,
reached only a third of the rule's utility; which of these changes mattered was
not tested. One training seed says nothing about how reliably PPO gets there,
and a policy trained among rule-followers may fail among copies of itself.

## Learned taxation: `crates/python/examples/taxes.py`

**Question.** Does a planner that learns to set taxes every period beat the
best policy that never changes, and does the answer survive when agents adapt?

**Expectation.** A small gain from reacting to the state of the economy, and
less once agents adapt.

**Design.** 256 founders on a 40 by 40 map with two goods, families, money, an
auction, and a treasury that pays out all it has. Every 10 ticks, for 30
periods, the planner picks a tax on income (0, 10, 25, or 50%), wealth (0, 1, or
5%), estates (0, 50, or 100%), and sales (0, 10, or 30%). It maximizes
equality-adjusted welfare: mean welfare times survivors per founder times one
minus the Gini of goods. That is one of seven objectives on offer and not a
recommendation. The best fixed policy is the best of all 108 on 20 other worlds;
the planner learns with PPO for 60,000 decisions, one training seed.

In the first society agents follow the built-in rule. For the second, one agent
first learns with PPO how much to value money, with weights 1, 2, 4, 8, or 16 and
4 for everyone else, in worlds with different fixed taxes. Then everyone adopts
its policy. Means over all periods in 100 evaluation worlds, and paired
differences from the best fixed policy:

| Society | Policy | Objective | Survivors per founder |
| --- | --- | ---: | ---: |
| rule | best fixed | 20.33 | 1.73 |
| rule | no tax | -4.11 ± 0.41 | -0.25 ± 0.05 |
| rule | learned | -0.11 ± 0.45 | +0.01 ± 0.05 |
| adapted | best fixed | 26.47 | 2.06 |
| adapted | no tax | -2.90 ± 0.23 | -0.13 ± 0.02 |
| adapted | learned | -0.10 ± 0.27 | +0.01 ± 0.02 |

**Result.** Learning finds a policy as good as the best fixed one and no better.
Both clearly beat no tax. The best fixed policy takes whole estates and 30% of
sales, and in the adapted society also 1% of wealth. Two of these rates are the
highest on offer, so the true optimum may lie beyond them.

**What adaptation means here.** The trained agent learned one thing: to value
money at 2 instead of 4, at every age and under every tax. So the second society
differs from the first by a constant, and does not respond to policy. The
question of whether tax policy survives agents who react to it remains open.
The constant matters more than any tax: without taxes the objective is 16.2 at
a weight of 4, 23.6 at 2, and 28.7 at 1. What was best for one agent among
neighbors at 4 is not what would be best for all.
