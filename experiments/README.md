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

## Which way people turn

Often several cells in sight are equally good and equally near. Until model version 8 the one with the
lowest index won. On a map without clusters, with one good, that pushed the mean person almost four rows toward the first
within 50 ticks (30 worlds, seeds 101 to 130). Now a draw decides, for each person and tick anew, and
`ties = "index"` brings the old rule back.

**This changed results, and earlier versions of this page were wrong.** With the old rule, varied sight
seemed to lower the Gini coefficient by 0.019, and clustering the land to raise it by 0.11. The first is a
rise of 0.034, and of the second 0.009 remains. The three studies that follow have been run again with the draw.

We ran the later studies under both rules, over the same 30 seeds. They keep the old rule in their files, so their tables can
still be reproduced. Their main conclusions hold, with these differences under the draw:

- Inheritance adds 432 ± 56 survivors instead of 382 ± 12.
- Funding: the wealth tax no longer lowers the Gini of cash (+0.002 ± 0.009 instead of -0.011 ± 0.010), and
  the sales tax no longer costs survivors (-8 ± 19 instead of -25 ± 16).
- Free industries grow sooner. In `competition.toml` the median person loses 51 ± 7 goods to machines at
  tick 300 instead of 30 ± 8. In `ages-competition.toml` 20 of 30 worlds with newborn founders and 17 with mixed ages
  take off by tick 500 instead of 11 and 13, and such firms then add 26 ± 15 and 18 ± 13 to the median.
  With children until 50 all 30 worlds of `competition.toml` take off between ticks 200 and 302 instead of 212 and 298.
- With 16 entrants instead of one, free industries make 70% more at tick 500 instead of 73%.
- No world of `scales.toml` dies out.

The reform study has the same design as the [notebook on reform](../notebooks/5_reform.ipynb), which uses the draw:
there abolishing the tax makes cash more equal, but no longer clearly goods (-0.003 ± 0.005). The runs of 2,000 ticks and
the checks on seeds 101 to 112 have been made only under the old rule.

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
| homogeneous | 218.8 | 0.254 | 0.108 |
| vision | +8.6 ± 2.9 | +0.034 ± 0.006 | +0.030 ± 0.005 |
| metabolism | +9.9 ± 3.9 | +0.119 ± 0.010 | +0.143 ± 0.009 |
| both | -6.5 ± 3.7 | +0.106 ± 0.009 | +0.122 ± 0.009 |

**Result.** Identical agents reach a Gini of 0.25 from place and competition
alone. Varying either trait raises both measures, as expected, and metabolism matters
over three times as much as sight. Varying both adds no more than varying
metabolism alone.

## Geography: `geography.toml`

**Question.** Does clustering the same land into peaks matter?

**Expectation.** Clusters raise inequality, because sight is short.

**Design.** Homogeneous agents. The control shuffles the cells of the two-peak
map, so both arms hold the same set of capacities and differ only in
arrangement.

| Arm | Survivors | Gini | Mean wealth |
| --- | ---: | ---: | ---: |
| scattered | 338.4 | 0.245 | 31.3 |
| peaks | -119.6 ± 3.2 | +0.009 ± 0.007 | +16.0 ± 0.9 |

**Result.** Clustering costs a third of the survivors and leaves the others half as
rich again. Against the expectation, it barely changes how equal they are. The design does not
follow individuals, so it says nothing about mobility.

## Drought: `drought.toml`

**Question.** What does a temporary drought do to a settled economy?

**Expectation.** Agents with little stored sugar die.

**Design.** Default agents. Each seed runs once to tick 100; then one copy
continues and the other loses all standing sugar before regrowth for ten
ticks. Outcomes are read 90 ticks after the drought ends.

| Arm | Survivors | Gini | Mean wealth |
| --- | ---: | ---: | ---: |
| undisturbed | 166.6 | 0.363 | 181.6 |
| drought | -4.4 ± 0.9 | +0.002 ± 0.004 | -7.8 ± 1.0 |

**Result.** About 3% of the population is lost and stays lost, since nobody is
born, and the rest are 4% poorer. The Gini shows no clear change, but the dead are no longer
counted in it.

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

## Reform: `reform.toml`

**Question.** What does a tax reform do to a society that grew up under another tax?

**Expectation.** From the study of basic income: less tax makes cash more equal.

**Design.** The world of `ubi.toml` with a flat tax of 25%. Every seed lives through 250 ticks
once. Then one arm keeps the tax, one abolishes it, and one doubles it, for another 250 ticks.
All pay out what they collect.

| Arm | Survivors | Gini, goods | Gini, cash | Below half the median |
| --- | ---: | ---: | ---: | ---: |
| keep 25% | 1,303.4 | 0.329 | 0.332 | 32.5% |
| abolish | -2.5 ± 19.2 | -0.009 ± 0.005 | -0.020 ± 0.006 | -4.7 ± 1.5 |
| raise to 50% | -14.6 ± 16.0 | +0.015 ± 0.006 | +0.024 ± 0.007 | +0.7 ± 1.3 |

**Result.** As in the study of basic income, a higher tax on revenue leaves cash and goods less
equal, now also for a society that is past the loss of its founders, and with no world extinct. The
reason given there applies here too and is equally untested.

## Starting ages: `ages.toml` and `ages-tax.toml`

**Question.** Founders are all newborn, so their generation dies at about the same time. Do the
results above depend on that?

**Expectation.** The swings in the first few hundred ticks do, and the comparisons at tick 500 do not.

**Design.** With `mixed_ages` each founder starts at any age below their lifespan. `ages.toml`
repeats the inheritance study with both kinds of founders. `ages-tax.toml` does so for the basic
income, but in a world where people can have children until 100 and not only until 50, because in the
original world societies with mixed ages do not survive. That change was chosen on seeds 101 to 106.

| Effect | Founders | Survivors | Gini, goods | Gini, cash |
| --- | --- | ---: | ---: | ---: |
| inheritance | newborn | +382.0 ± 11.8 | +0.192 ± 0.019 | |
| inheritance | mixed | +379.7 ± 13.3 | +0.184 ± 0.014 | |
| tax of 25% | newborn | -9.4 ± 13.0 | +0.005 ± 0.003 | +0.013 ± 0.003 |
| tax of 25% | mixed | +2.8 ± 9.4 | +0.009 ± 0.003 | +0.017 ± 0.003 |
| tax of 50% | newborn | -7.2 ± 10.7 | +0.015 ± 0.003 | +0.033 ± 0.003 |
| tax of 50% | mixed | +5.0 ± 9.2 | +0.016 ± 0.003 | +0.034 ± 0.003 |

**Result.** Both findings hold. Inheritance raises inequality and population by as much, and a tax on
revenue leaves goods and cash less equal although all of it is paid back.

**What does depend on it is survival.** In the original world of `ubi.toml`, 27 of 30 societies with mixed
ages die out, and none with newborn founders. Many founders are then past 50 and have no
children, while the others are too few after the famine of the first ticks. More founders do not
help: in a pilot with 1,800 instead of 400, five of six died out. The studies of taxes, funding, credit,
automation, competition and governance all start from newborn founders with children until 50, so they
describe societies that got through a bottleneck which a more ordinary population would not have survived. By
tick 250 ages are spread evenly, so `reform.toml`, which changes the tax only then, does not
depend on the start in that way.

## Firms and starting ages: `ages-firms.toml`, `ages-competition.toml`, `ages-governance.toml`

**Question.** Do the findings about banks, machines, who may open a firm, and votes, all below, depend on
founders who are all newborn?

**Expectation.** The early effects do, and those at tick 500 do not.

**Design.** The credit, automation, competition and governance studies again, each arm once with newborn and once
with mixed founders, and with children until 100 as above. No society dies out. Differences at tick
500 unless noted, over 30 seeds:

| Effect | Outcome | Newborn | Mixed |
| --- | --- | ---: | ---: |
| bank, tick 50 | output | +463 ± 12 | +404 ± 19 |
| bank | output | -118 ± 39 | -147 ± 39 |
| dear credit | output | -1,407 ± 27 | -1,391 ± 43 |
| machines | output | +4,061 ± 44 | +4,127 ± 37 |
| machines | median goods | +14.3 ± 1.3 | +13.4 ± 1.4 |
| machines | Gini of goods | +0.127 ± 0.010 | +0.134 ± 0.011 |
| productive firms | median goods | +137 ± 5 | +88 ± 4 |
| entry | median goods | +358 ± 10 | +339 ± 13 |
| entry and own prices | median goods | +14 ± 15 | +7 ± 8 |
| vote per person | median goods | +5.2 ± 1.3 | +5.8 ± 0.9 |
| vote per person | Gini of goods | -0.109 ± 0.006 | -0.116 ± 0.006 |

**Result.** Starting ages change no sign, and every vote, per person or per coin, still ends at a tax of 100%. They change one size, that of better technology. Part of that is
coarse money: more people die without heirs early on, their money is lost, and prices reach nine
coins sooner. With 16 and 64 times the money, on seeds 101 to 112, the median differs by -24 ± 13 and
-29 ± 14 instead of -53 ± 11. We have not traced the rest.

**What does matter is how long people have children.** With children until 100, free firms that set their
own prices leave the median where it is at tick 500, for both kinds of founders. With children until 50 they
raise it nearly eightfold. The end is the same and only the time differs. Such an industry stays tiny until it
takes off, here counted as the first tick after 60 at which 30% of people have a job. With children until 50
all 30 worlds get there between ticks 212 and 298. With children until 100, 11 of 30 do by tick 500, or
13 with mixed ages. Over 2,000 ticks on seeds 101 to 112, 35 of 36 worlds take off, and the median
world of each kind then has about 2,300 firms and 93% of people in jobs. Children until 50 cause a
shrunken population around tick 100, 110 people instead of 411, with more than three times the cash
each. That may be why more people can afford to found a firm there, but we have not tested it.

A comparison of free industries at one tick therefore mostly measures which took off first.

## Credit: `credit.toml`

**Question.** What does a bank add when firms cannot pay wages out of their own
money?

**Expectation.** Firms with credit hire and grow like firms founded with enough
money, and expensive credit helps less.

**Design.** 400 founders with families, two goods and 100,000 in cash each, and
20 firms with 5,000. The control has no bank. The *bank* arm lends at 0.5% per
tick from a reserve of a million, *dear* at 10%, and *rich* firms start with
200,000 and no bank. Differences from the control at tick 50 and at the end;
output counts harvests and production.

| Arm | Population, 50 | Output, 50 | Population, 500 | Output, 500 | Employed, 500 |
| --- | ---: | ---: | ---: | ---: | ---: |
| unbanked | 186.6 | 714.8 | 2,009.2 | 4,823 | 17.4% |
| bank | +81.2 ± 3.8 | +463 ± 12 | -51.1 ± 22.5 | -154 ± 35 | -0.6 ± 0.3 |
| dear | +69.5 ± 3.9 | +307 ± 14 | -410.2 ± 24.2 | -1,309 ± 39 | -9.6 ± 0.3 |
| rich | +84.0 ± 5.6 | +481 ± 18 | +17.3 ± 33.0 | +35 ± 49 | +0.3 ± 0.4 |

**Result.** Credit matters while money is scarce relative to wages, and then
stops. Early on a day's wage often exceeds what an unbanked firm owns, so it
hires hardly anyone, and fewer people survive. The bank replaces the missing
money about as well as an endowment. Prices and wages fall as the population and
its goods grow, until firms can pay their workers by themselves, and by tick 300
there is no lending at all.

After that the interest rate only does harm, even without loans, because the
investment rule counts interest as a cost of capital. At 10% firms stay small.
That is an assumption about firms and not a finding about banks. No firm went
bankrupt in any arm.

## Automation: `automation.toml`

**Question.** Who gains when machines can do the work?

**Expectation.** Output rises, jobs and wages fall, and owners gain most.

**Design.** The bank arm above is the control, *labor*. In the *machines* arm a
unit of capital does 2% of a worker's work by itself from tick 250 on, so both
arms share their history until then. In the *productive* arm firms are twice as
productive from the start and still need people; it shows better technology
without replacement, but it differs from the control for longer. The real wage is
in units of goods at the mean price. Differences from the control:

| Outcome | Labor, 300 | Machines, 300 | Labor, 500 | Machines, 500 | Productive, 500 |
| --- | ---: | ---: | ---: | ---: | ---: |
| population | 1,643 | -219 ± 17 | 1,958 | +281 ± 21 | +410 ± 40 |
| output | 4,290 | +3,781 ± 28 | 4,669 | +4,203 ± 36 | +7,624 ± 156 |
| employed | 20.2% | -17.6 ± 0.7 | 16.8% | -1.4 ± 0.9 | +50.7 ± 1.1 |
| real wage | 2.06 | -0.17 ± 0.03 | 2.04 | -0.42 ± 0.03 | +0.90 ± 0.07 |
| mean welfare | 26.4 | -4.7 ± 0.4 | 24.9 | +20.5 ± 0.9 | +80.6 ± 2.9 |
| median goods | 29.8 | +0.2 ± 0.4 | 29.0 | +2.4 ± 0.7 | +63.0 ± 5.2 |
| Gini of goods | 0.548 | -0.065 ± 0.005 | 0.551 | +0.127 ± 0.007 | +0.100 ± 0.009 |

**Result.** Machines nearly double output, but the gain goes to few: mean welfare
rises by 82% and the median holding by 8%. Real wages fall by a fifth. Technology
that needs people raises the median more than threefold.

The way there is a crisis. From tick 261 to 290 firms put over 99% of what they
make into machines, sell next to nothing, pay no dividends, and hire on credit
until they cannot pay interest. Every one of the 30 worlds had bankruptcies, all between ticks 260 and
298. They cost the bank 97% of its million on average, and its deficit remains
in 17 worlds. Jobs nearly disappear and the population shrinks, before sales
resume and both recover. The firms' rule causes this: it invests a tenth of its
capital whenever one more tick of output pays for it, and does not foresee that
it runs out of cash. More careful firms might avoid the crisis.

That the gain goes to few holds for a fixed number of firms. The next study lifts
that limit.

## Competition: `competition.toml`

**Question.** Does it change who gains from machines if anyone can open a firm, and
if firms set their own prices?

**Expectation.** Entry spreads the gains and lowers prices. A few firms that set
prices hold goods back.

**Design.** Four kinds of industry, each with and without the machines of the study
above. *Fixed* is the old one: 20 firms that ask a tenth less than the last price. With
*pricing* each firm raises its price by 5% after selling out and lowers it
otherwise. With *entry* people open and close firms with a horizon of 50 ticks.
*Free* has both. A government without taxes pays out money that has no heirs;
otherwise money vanishes and prices fall to a few units. Median goods per person,
without machines and the difference they make, over 30 seeds:

| Industry | Firms, 500 | Without, 350 | Machines, 350 | Without, 500 | Machines, 500 |
| --- | ---: | ---: | ---: | ---: | ---: |
| fixed | 20 | 30.4 | -1.8 ± 0.6 | 29.8 | +4.4 ± 0.7 |
| pricing | 20 | 27.6 | +0.8 ± 0.8 | 27.6 | +6.8 ± 0.9 |
| entry | 785 | 138 | +103 ± 9 | 271 | +119 ± 16 |
| free | 704 | 98 | -53 ± 6 | 230 | +826 ± 42 |

**Result.** Who may open a firm matters more than the machines. Without any
machines, entry raises the median ninefold by tick 500 and employment from 18% to
77%, and firms make ten times as much. Returns to scale decrease, so many small
firms get more out of the same people and capital than 20 large ones. Prices
set by a fixed 20 firms do the opposite: at tick 250 they make 83% less and employ 4%
instead of 21%.

With free firms, machines are first a loss and then a gain. At tick 300 11% of
people have a job instead of 58% in the world without machines, and at 350 the
median is half as high, while firms put most of what they make into machines. By
tick 400 the median is ahead, and at 500 it is 4.6 times that of
the world without machines, and the Gini coefficient is lower (-0.08) instead of
higher (+0.13) as with fixed firms. The tenth percentile does not share in this: it
is 2.7 units lower at tick 500. Real wages are about half in both worlds with
entry, so the gain does not come from work.

The wave of bankruptcies after the machines arrive returns in every world where
firms do not set prices. With pricing it is gone but for 4 cases in one world. Why
has not been traced.

**How far to trust it.** The machines make goods so plentiful that prices reach the
smallest unit of money, in the median world with free firms below ten units at tick
393, and in the *entry* arm at tick 342, where the rule of asking a tenth less stalls at
nine. The study below shows that the results of *fixed* and *free* survive finer money;
*entry* without own prices was not repeated. The strength of the machines does matter:
on seeds 101 to 112, with machines a quarter as strong, the median at 500 rises by 18%
(40 ± 22) with free firms and by 3% with fixed ones. So does demography, because it sets
when free industries take off, as the study of firms and starting ages above shows.

In the same seeds the order, a loss at tick 300 and a gain at 500, also held with
horizons of 25 and 100 ticks, price steps of 2% and 10%, and founding cash of 50,000.
With founding capital of 300 instead of 100 few people can open a firm: about 16
exist without machines, there is no loss at 300, and the gain at 500 is smaller, from
28 to 84.

Firms rarely close, 15 per world and 12 of them in the first 100 ticks. After tick
250 a firm opens for each good in almost every tick, which is the most the rules
allow here, so the speed of all this is set by that limit. The next study lifts it.

## Money and entry: `scales.toml`

**Question.** Do these findings depend on how finely money is counted, or on how many
firms may open at once?

**Expectation.** Coarse money distorts the arms in which prices fall far. A higher limit
speeds up what happens anyway.

**Design.** The *fixed* and *free* arms, with and without machines, with every sum of money
multiplied by an eighth, 1, 8 and 64. Nothing but rounding differs. Two more
pairs of *free* arms, at 64, let 4 and 16 firms per good open in a tick instead of one.
Median goods per person, without machines and the difference they make, over 30 seeds:

| Industry | Money | Entrants | Without, 300 | Machines, 300 | Without, 500 | Machines, 500 | Median price, machines, 500 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| fixed | 1/8 | | 30.2 | -2.6 ± 0.3 | 29.6 | +5.3 ± 0.7 | 11 |
| fixed | 1 | | 30.6 | -2.7 ± 0.4 | 29.8 | +4.4 ± 0.7 | 92 |
| fixed | 8 | | 30.3 | -2.8 ± 0.3 | 29.7 | +4.6 ± 0.6 | 741 |
| fixed | 64 | | 30.5 | -2.5 ± 0.4 | 29.9 | +4.7 ± 0.5 | 5,799 |
| free | 1/8 | 1 | 70.6 | -42 ± 8 | 242 | +135 ± 29 | 1 |
| free | 1 | 1 | 58.2 | -30 ± 8 | 230 | +826 ± 42 | 1 |
| free | 8 | 1 | 58.3 | -30 ± 8 | 231 | +780 ± 43 | 1 |
| free | 64 | 1 | 57.0 | -29 ± 8 | 222 | +749 ± 73 | 20 |
| free | 64 | 4 | 78.8 | -45 ± 11 | 289 | +698 ± 69 | 1 |
| free | 64 | 16 | 83.5 | -50 ± 13 | 347 | +626 ± 77 | 1 |

**Result.** From the money of the studies above upward, the intervals of each effect
overlap, so those sizes stand. An eighth of the money cuts the gain at 500 to a sixth.
With free firms and machines, prices fall so far that a unit costs one coin at tick 500 even with
eight times the money.

The limit on entry sets sizes and no sign. With 16 entrants instead of one, free
industries without machines make 73% more at tick 500, the first loss from machines is larger, and the later
gain is smaller. In that arm with machines most worlds reach 4,096 firms, the most a world can hold, so its
size at tick 500 is set by that limit instead.

One of the 30 *free* worlds at 64 dies out before machines arrive, with every limit on
entry. It counts as zero in both arms of a pair.

## Governance: `governance.toml`

**Question.** What income tax do people choose, does it matter whether votes
count per person or per unit of cash, and what does the choice do once machines
arrive?

**Expectation.** The majority earns less than the mean and chooses a high tax.
Votes by cash choose a lower one.

**Design.** The world of the machines arm with a government that pays out all it
has equally every 10 ticks. It taxes income at 0% (*untaxed*), at 50% (*half*),
or at a rate that starts at 0% and moves 5 points at each vote, one vote per
person (*people*) or per unit of cash (*money*). At the end:

| Outcome | Untaxed | Half | People | Money |
| --- | ---: | ---: | ---: | ---: |
| tax rate | 0% | 50% | 100% | 100% |
| population | 2,317 | +8 ± 19 | +63 ± 14 | +69 ± 13 |
| mean welfare | 39.6 | -2.7 ± 0.9 | -4.7 ± 0.7 | -4.3 ± 0.6 |
| median goods | 34.2 | +1.2 ± 0.7 | +4.7 ± 0.7 | +5.1 ± 0.8 |
| Gini of goods | 0.628 | -0.028 ± 0.008 | -0.068 ± 0.006 | -0.068 ± 0.005 |
| Gini of cash | 0.649 | -0.070 ± 0.010 | -0.127 ± 0.010 | -0.127 ± 0.007 |
| output | 8,986 | -17 ± 61 | +21 ± 68 | +0 ± 68 |

**Result.** Both votes take all income in every world. Counting cash slows this
down, to a mean of 90% at tick 250, and does not change where it ends. Income is
so concentrated that people below the mean also hold most of the cash. Full
taxation gives the median person 14% more goods and narrows inequality. The mean
falls because the rich lose more than others gain, and output does not change.

That last point is an assumption at work. Agents who follow the built-in rule do
not work or sell less when taxed, and voters do not expect them to, so nothing
speaks against a rate of 100%. The bank fails here too, in every arm. This
study shows what a given institution chooses, and not that people would build
it: nobody in the model can found or refuse a government.

## Saving: `saving.toml`

**Question.** Did the credit study depend on nobody being able to save at the bank?

**Expectation.** No. Interest on deposits moves the bank's earnings from everyone to savers, and
those earnings are small.

**Design.** The *bank* arm of the credit study is the control, *public*. In the other arms people
keep half, 90%, or 99% of their money on deposit, as in ADR 16, and the bank promises them the
0.5% a tick it charges firms. That is more than it ever earns, so savers share all its earnings in
proportion to their deposits. *All, unpaid* keeps 99% without interest. The last pair repeats the
control and *all* with founders of mixed ages who have children until they die. At tick 500:

| Outcome | Public | Half | Most | All | All, unpaid |
| --- | ---: | ---: | ---: | ---: | ---: |
| population | 1,962 | -12.4 ± 24.8 | -6.1 ± 28.6 | -179.5 ± 37.0 | -192.6 ± 45.4 |
| output | 4,686 | -28 ± 38 | -36 ± 42 | -335 ± 59 | -341 ± 69 |
| employed | 16.7% | +0.1 ± 0.4 | -0.4 ± 0.4 | -1.7 ± 0.5 | -1.7 ± 0.5 |
| median goods | 29.3 | -0.2 ± 0.4 | -0.1 ± 0.4 | +3.3 ± 0.6 | +3.3 ± 0.5 |
| mean welfare | 25.3 | -0.2 ± 0.7 | +0.2 ± 0.7 | +9.2 ± 1.0 | +9.8 ± 1.2 |
| Gini of goods | 0.552 | -0.003 ± 0.008 | +0.004 ± 0.008 | +0.049 ± 0.009 | +0.051 ± 0.009 |

**Result.** Up to 90% saved, nothing changes clearly but the cash people carry. Interest makes no
difference either: over the 500 ticks the bank earns 290,000 in a world where firms pay 82 million
in wages, 0.35% as much. Comparing *all* with *all, unpaid*, no outcome moves beyond its margin. So
the credit study does not depend on the absence of deposits.

Saving 99% does matter, through cash alone. Bids are limited to cash, so prices fall: over the run
firms take 27 million instead of 121 for 12% fewer units, and pay 20 million in wages instead of
82. The sign of the effect on population depends on the founders. With newborn founders 180
fewer people live at tick 500, but 75 more (± 8, on 280) at tick 50, when 5.3 points fewer have a
job and people harvest 86 more units of sugar; why fewer jobs then keep more people alive was not
traced. With founders of mixed ages 31 more live at tick 500 (± 24, on 2,134). In both, survivors
are richer and better off. No world died out in any arm; the smallest had 1,623 people at the end.

**How far to trust it.** Saving here is a fixed share, the same for everyone, so this shows what
the rules of the bank do and not how people save. A rate that responds to the bank's earnings, or
savers who respond to the rate, may differ.

## Materials: `materials.toml`

**Question.** How much of what firms achieve in the earlier studies depends on goods made of labor
and capital alone?

**Expectation.** Materials cost firms what they use, so output net of materials and employment
fall about in proportion to the share used up.

**Design.** As in ADR 18, every unit of sugar uses up part of a unit of spice and every unit of
spice part of a unit of sugar, bought at the market from people and from the other industry. Fixed
firms and open entry, as in the competition study and under random ties, run with no materials, a
tenth, a fifth, and two fifths of a unit. The last pair repeats entry with and without a fifth with
founders of mixed ages who have children until they die. Output counts units made of both goods,
before materials are used up. Fixed firms at tick 500, differences from no materials:

| Outcome | None | A tenth | A fifth | Two fifths |
| --- | ---: | ---: | ---: | ---: |
| population | 2,094 | -273 ± 57 | -551 ± 56 | -789 ± 19 |
| output | 1,450 | -366 ± 107 | -799 ± 155 | -1,448 ± 10 |
| employed | 17.5% | -4.3 ± 1.3 | -9.5 ± 1.9 | -17.5 ± 0.2 |
| median goods | 29.9 | -0.8 ± 0.3 | -1.5 ± 0.3 | -2.6 ± 0.4 |
| mean welfare | 22.1 | -3.0 ± 0.6 | -5.7 ± 0.7 | -8.2 ± 0.4 |
| Gini of goods | 0.498 | -0.048 ± 0.015 | -0.111 ± 0.018 | -0.179 ± 0.010 |

With entry, the industry is small until it takes off, so the table compares it at two ticks:

| Outcome | Tick | None | A tenth | A fifth | Two fifths |
| --- | ---: | ---: | ---: | ---: | ---: |
| firms | 250 | 290 | -25 ± 13 | -109 ± 19 | -265 ± 14 |
| employed | 250 | 61.0% | -8.2 ± 2.4 | -21.0 ± 4.4 | -58.3 ± 1.3 |
| median goods | 250 | 79.0 | -22.9 ± 4.7 | -41.0 ± 4.2 | -51.3 ± 4.0 |
| firms | 500 | 790 | -25 ± 13 | -116 ± 19 | -752 ± 18 |
| employed | 500 | 77.3% | -4.6 ± 1.5 | -4.2 ± 1.7 | -71.7 ± 1.8 |
| output | 500 | 14,440 | -815 ± 204 | -1,503 ± 261 | -13,785 ± 214 |
| median goods | 500 | 284 | -76 ± 10 | -138 ± 11 | -256 ± 12 |
| mean welfare | 500 | 242 | -65 ± 5 | -122 ± 6 | -227 ± 6 |
| population | 500 | 2,490 | -21 ± 11 | -60 ± 21 | -1,050 ± 50 |

**Result.** Losses grow faster than the share used up. With fixed firms a tenth of a unit costs a
quarter of all jobs and output, and two fifths end nearly all work: at tick 500 no world in that
arm employed more than 3 people. With entry a tenth costs 27% of the median at tick 500 and a fifth
49%, and with two fifths the industry does not take off: 38 firms on average at tick 500, and at
most 108. Net of what they use up, firms with entry make 18% less
with a tenth (11,831 units against 14,440) and 32% less with a fifth. Why a tenth of the cost
loses a quarter of the jobs was not traced; that what a unit adds must still pay a wage above what
people can harvest themselves would explain a threshold, but this was not measured.

With founders of mixed ages a fifth costs more than with newborn founders: at tick 500 35 points
of employment (± 12, on 73%) and 278 of the median (± 23, on 365), against 4 points and 138.
At tick 250 it costs 48 points (± 5, on 62%), so here too the industry takes off later.

No world died out in any arm; the smallest at the end had 1,235 people. Materials deepen the
fall of the first generation, though: over all seeds, the smallest population at any tick was 136
in both arms without materials and newborn founders and 119 with mixed ones, and between 36 and 70
in every arm with materials.

**How far to trust it.** Each good uses the other at a fixed rate with no substitute, and firms
buy one tick ahead for a tenth more workers, so a firm without materials grows slowly. The bid,
a tenth above the last price, was chosen and not calibrated. With only two goods each industry is
the other's supplier, a loop that real input–output tables dilute over many goods.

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

**Question.** Does the best tax policy change when agents respond to taxes, and
does a planner that sets taxes every period beat the best policy that never
changes?

**Expectation.** Taxes achieve less when agents respond, the best rates are
lower, and reacting to the state of the economy brings a small gain.

**Design.** 256 founders on a 40 by 40 map with two goods, families, money, an
auction, and a treasury that pays out all it has. Every 10 ticks, for 30
periods, the planner picks a tax on income (0, 25, 50, or 90%), wealth (0, 1, 5,
or 20%), estates (0, 50, or 100%), and sales (0, 30, or 100%). It maximizes
equality-adjusted welfare: mean welfare times survivors per founder times one
minus the Gini of goods. That is one of seven objectives on offer and not a
recommendation. The best fixed policy is the best of all 144 on 20 other worlds;
the planner learns with PPO for 60,000 decisions.

There are three societies, and everyone walks by the built-in rule in all of
them.

- *Rule*: agents value money at 4 and sell at any acceptable price.
- *Responsive*: agents share a learned formula for how much to value money and
  what markup to demand on a sale, given the tax rates and the share of life
  lived. It is learned for 150 generations of 32 worlds under random fixed taxes
  by an evolution strategy that scores each life against its compatriots, so it
  rewards what is good for the agent and not what is good for society.
- *Blind*: the same formula, but agents believe there are no taxes. Without
  taxes it is the same society as the responsive one, so the difference between
  the two is the response.

Everything was run with `--seed 1` and `--seed 2`, which change the learned
formula and the planner but not the evaluation worlds.

**Do agents respond?** Mean markup, and sales per head per tick, over the later
half of 100 worlds, without taxes and with a 90% income tax:

| Seed | Society | Markup untaxed | Markup taxed | Sales untaxed | Change in sales |
| --- | --- | ---: | ---: | ---: | ---: |
| | rule | 0% | 0% | 0.522 | -17.5% ± 15.0 |
| 1 | blind | 128% | 127% | 0.158 | +39.4% ± 1.3 |
| 1 | responsive | 128% | 240% | 0.158 | +12.4% ± 1.4 |
| 2 | blind | 171% | 171% | 0.145 | +34.4% ± 1.5 |
| 2 | responsive | 171% | 531% | 0.145 | -5.4% ± 1.3 |

They do: they ask for more and sell less than agents who ignore the tax. Why
sales of the blind rise was not tested; buyers spending what the tax pays out
would explain it.

**What does it do to policy?** The objective over all periods in 100 evaluation
worlds, and paired differences from the best fixed policy with 95% margins:

| Seed | Society | Best fixed policy | Its objective | No tax | Learned |
| --- | --- | --- | ---: | ---: | ---: |
| 1 | rule | estates 100%, sales 30% | 20.33 | -4.11 ± 0.41 | -0.37 ± 0.36 |
| 1 | blind | estates 100%, wealth 5% | 30.70 | -1.49 ± 0.20 | +0.27 ± 0.19 |
| 1 | responsive | estates 100%, wealth 5% | 30.08 | -0.87 ± 0.19 | +0.22 ± 0.19 |
| 2 | rule | estates 100%, sales 30% | 20.33 | -4.11 ± 0.41 | -1.00 ± 0.38 |
| 2 | blind | estates 100% | 30.72 | -1.71 ± 0.11 | -0.75 ± 0.22 |
| 2 | responsive | estates 100%, wealth 1% | 30.46 | -1.45 ± 0.20 | -0.73 ± 0.19 |

**Result.** Taxing estates whole is best in every society, no income tax is ever
chosen, and the policy that is best for the blind is as good for the responsive
as their own best (seed 1: the same policy; seed 2: +0.12 ± 0.17). So the best
policy survives this response. Its benefit may not: under the policy best for
the blind, responding lowers the objective by 0.62 ± 0.20 in seed 1, which is 42%
of the gain over no tax, and by 0.13 ± 0.18 in seed 2, which is no clear change.

Learning to set taxes is not reliably better than a fixed policy. With seed 1
the planner beats it slightly in both learned societies and loses under the
rule; with seed 2 it loses in all three. It beats no tax every time.

How agents trade matters more than any tax. Without taxes the objective is 16.2
under the rule and 29.0 to 29.2 under the learned formulas.

**Limits.**

- There are two training seeds, and the learned formulas differ. In both,
  agents value money less under every tax and ask for more under income and
  estate taxes, by different amounts. The markup under sales and wealth taxes
  moves in opposite directions.
- The formula is linear in the tax rates, on a logarithmic scale. It was not
  shown to be the best response to any tax.
- Agents learn first and are then frozen while the planner learns. Neither
  reacts to the other's learning.
- Agents can respond only in how they trade. They cannot work less, move away,
  hide income, or give wealth away before death, so a whole estate tax meets
  little resistance. It is also the highest rate on offer.
