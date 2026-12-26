# Calibration

**On data it generated itself, the calibration's 95% confidence set contains the truth and pins down
three of four settings: both lifespans and the last fertile age. Sight it cannot identify.** Over 20
drawn truths, the settings it calls identified contain their truth 33 times in 34, against 43 in 57 for
the standard errors it replaces, but the set holds the whole truth in only 15 of the 20, and its test is
too liberal. **Against the United States in 2024, the data are consistent with 1 of 447 candidates, so
no setting is identified, and the model misses the richest tenth's share and both held-out moments.**
Matching a few moments would not show that the model describes a real economy, and here it does not even
match them.

```sh
target/release/sugarscape calibrate calibration/recovery.toml        # 7 min on 4 threads
target/release/sugarscape calibrate calibration/united-states.toml   # 5 min on 4 threads
```

```python
import sugarscape as ss

found = ss.calibrate("calibration/recovery.toml")
found.parameters, found.moments, found.effects, found.evaluations
```

The [notebook](../notebooks/12_calibration.ipynb) draws both calibrations. Every number on this page
comes from the commands on it, at the commit that last changed it, model version 10.

## The method

The simulated method of moments: find the settings whose worlds, on average, look like the data. A
*moment* is one metric averaged over a world's ticks after `settle`; the metrics crate's README defines
each. Every candidate runs on the same `replications` seeds from `seed`, so that two candidates differ
by their settings and not by luck. A Latin hypercube of `design` points comes first, then a compass
search on whole numbers from its best `starts` points; the search moves one setting at a time, then two
at a time where one setting trades against another, and halves its steps until steps of one improve
nothing. The objective weighs every target by one over its variance between worlds, averaged over the
design. The estimate is where the search ends.

How well the data pin the settings down is a **95% confidence set**: every candidate that Hotelling's
test does not reject, at 5%, as having made the data. With `K` targets, `S` surviving worlds of the
candidate and `D` worlds behind the data, the gap `d` between their means has covariance
`Ω (1/S + 1/D)`, where `Ω` is the covariance of the targets between the candidate's own worlds. The
candidate is in the set when `d'Ω⁻¹d / (1/S + 1/D)` is at most `(S−1)K/(S−K)` times the 95% quantile of
`F(K, S−K)`. Latin hypercubes of 16 points in a box around the set, widened by an eighth of every range,
run until a round leaves the box unchanged, so that the set's edges are found. A setting's interval runs
from its least to its greatest value in the set. If the model made the data and its targets were
normal across worlds, the truth would be in the set 95% of the time. It is not: on 500 drawn truths the
test rejects the truth 59 times rather than about 25, because the targets are not normal, as
[the tails](#why-the-test-is-too-liberal-heavy-tails) show.

A setting is **not identified** when its interval spans over half its range, or when the set holds only
one value of it, which cannot say how far the set reaches. A star marks an interval that reaches the
edge of the range, beyond which the set may go on. For simulated data, the truth runs on the search's
seeds only after the set is built, and the report says whether it lies in the set.

A world is one observation. Its people and its ticks depend on each other, so every spread here is
between worlds, and a country is one world. Statistics describe the worlds that survive, as the data
describe an economy that did; a candidate where most of its worlds die out has no objective and is never
in the set. *Held-out* moments take no part in the search. The report gives the interval that the data
would fall in if the model at the estimate had made them, and calls a moment *inside* when the data fall
in that interval at the estimate or at any other candidate in the set.

## Recovery: `recovery.toml`

A world with mixed founder ages, inheritance, and four settings to find. The data are means over the 32
worlds of seeds 1001 to 1032 at a known truth; the search uses seeds 1 to 16. The truth lies in the 95%
set, which holds 109 of the 573 candidates run.

| Setting | Range | Truth | Estimate | 95% set | Identified |
| --- | --- | ---: | ---: | ---: | --- |
| `lifespan.0`, the shortest life | 50–100 | 70 | 71 | 67–75 | yes |
| `lifespan.1`, the longest life | 101–160 | 120 | 113 | 101–128* | yes |
| `fertility.1`, the last fertile age | 25–60 | 45 | 44 | 40–47 | yes |
| `vision.1`, the farthest sight | 1–10 | 6 | 7 | 2–10* | no: spans over half its range |

| Moment | Role | Data | Model | 95% interval | Inside |
| --- | --- | ---: | ---: | ---: | --- |
| `death_rate` | target | 0.01209 | 0.01216 | ± 0.00053 | yes |
| `birth_rate` | target | 0.01298 | 0.01291 | ± 0.00040 | yes |
| `top_tenth_share` | target | 0.45801 | 0.46013 | ± 0.01034 | yes |
| `elderly_share` | target | 0.21903 | 0.21719 | ± 0.01594 | yes |
| `bottom_half_share` | held out | 0.16044 | 0.14656 | ± 0.00575 | yes, in the set |
| `top_hundredth_share` | held out | 0.10734 | 0.09920 | ± 0.00554 | yes, in the set |

**Sight is not identified.** Its slopes on every target are within their margins, which are five to ten
times those of the other settings. In 16 paired worlds of this world with the farthest sight 6, sight 9
moved no metric of wealth, inequality, births, deaths or ages beyond its 95% margin, and sight 2 moved
the death rate, the elderly share and the population just beyond theirs.

**The elderly share identifies the lives.** With the poorer half's share as a target in its place, the
set spanned 53 to 89 for the shortest life and 112 to 160 for the longest, along a ridge where one
trades against the other, and neither was identified. The longest life's interval reaches the bottom of
its range.

The objective is 0.016 at the estimate and 0.097 at the truth on the same seeds: the search found a
point that fits these 16 worlds better than the truth does, which is why the fits of the targets flatter
the estimate. Both held-out shares of wealth miss their intervals at the estimate itself and fall inside
at other candidates in the set, which the targets cannot tell apart from it.

**The truth was moved once.** The first truth, 70 to 130 years with fertility to 40, lies where some
worlds nearly die out and regrow: one of its 32 data worlds averaged 9 people after tick 250. Its
moments were heavy tailed, and the search with standard errors settled on sight 3 against a truth of 6.
Calibrating into such a region needs many more worlds than 16, or moments that do not average over a
collapse.

## Coverage: 20 drawn truths

```sh
python calibration/coverage.py calibration/recovery.toml --draw 20261227 --cases 20 \
    --search 110001 --truth 150001 --out coverage.csv
```

Case `i` draws a truth uniformly from shortest lives 60–90, longest 105–150, last fertile ages 40–55 and
sights 2–9, runs the search on seeds from `110001 + 100 i` and the truth on seeds from `150001 + 100 i`,
and otherwise uses `recovery.toml`. **Before** runs the same script against the package and file of
18a16a6: sandwich standard errors, the poorer half's share as a target and the elderly share held out.
Its interval is the estimate ± 1.96 errors, and a setting counts as identified when that commit said so
and the estimate was not on an edge. **After** is this page's method and file; the rule that a set of
one value identifies nothing came later and changes none of its verdicts. Each run took about two hours
on four threads shared with other runs.

| Setting | Before: identified | Truth inside | After: identified | Truth inside |
| --- | ---: | ---: | ---: | ---: |
| `lifespan.0` | 18 | 12 | 15 | 15 |
| `lifespan.1` | 14 | 12 | 4 | 4 |
| `fertility.1` | 19 | 15 | 13 | 13 |
| `vision.1` | 6 | 4 | 2 | 1 |
| All | 57 of 80 | 43, 75% | 34 of 80 | 33, 97% |

**Three failures remain.**

- **Sight called identified and wrong, once.** In case 16, the set put sight at 7 to 10 against a truth
  of 4, and the truth was not in the set. All three intervals that missed their truth, identified or
  not, are sight's: cases 7, 15 and 16. Over all 80 intervals, 77 contain their truth.
- **The truth is in the set in 15 of 20 cases, not 19.** The set rejects the truth in cases 7, 9, 10,
  14 and 16, more often than a 95% set should. In case 7 no target lies more than 1.5 standard errors
  from the data. The statistic, 20.95 against a critical value of 16.3, comes from the death rate and
  the elderly share together: across the 16 worlds they move in opposite directions, with correlation
  −0.88, while the data have both below the model, and that combination accounts for 20.6 of it. The
  test alone, restated in the script without the search, rejects the same five truths here.
- **The test is too liberal.** On 500 more truths drawn with fresh seeds, it rejects the truth 59
  times, 12%, where a test at 5% would reject about 25. A set built from it leaves out the settings
  that made the data about one time in eight. A setting's interval spans the whole set, so the
  intervals of identified settings missed less often, once in 34.

```sh
python calibration/coverage.py calibration/recovery.toml --test-only --draw 20261227 --cases 20 \
    --search 110001 --truth 150001                                # 5 of 20, 22 s
python calibration/coverage.py calibration/recovery.toml --test-only --draw 20261228 --cases 100 \
    --search 210001 --truth 250001                                # 7 of 100, 2 min
python calibration/coverage.py calibration/recovery.toml --test-only --draw 20261229 --cases 400 \
    --search 310001 --truth 360001                                # 52 of 400, 13 min
```

### Why the test is too liberal: heavy tails

```sh
python calibration/tails.py calibration/recovery.toml --draw 20261231 --cases 12 --seed 1000001   # 8 min
```

At each of 12 more drawn truths, the script runs 2,000 worlds and draws a candidate's worlds and 32
worlds of data from that one pool, 4,000 times. The candidate then did make the data, so a test at 5%
should reject it 5% of the time. The means over the 12 truths:

| Worlds per candidate | Drawn from | Rejected |
| ---: | --- | ---: |
| 16 | normal draws of the same means and covariance | 5.1% |
| 16 | the worlds | 10.6% |
| 32 | the worlds | 9.3% |
| 64 | the worlds | 7.8% |
| 128 | the worlds | 6.8% |

The test is therefore right for normal targets, and the worlds are not normal: a few lie far from the
rest, and 16 worlds usually miss them and understate the spread. At the two truths whose targets are
closest to normal, with a largest kurtosis of 3.3 and 3.4, it rejects 5.5% and 5.8%; at the worst, with
43, it rejects 21%. More worlds help slowly. A test that allows for such tails, or targets that a few
odd worlds cannot move, would be the repair, and neither is built.

The set is also more cautious than the errors were. The longest life is identified in 4 of 20 cases,
against 14, because the shortest and longest lives trade against each other along a ridge that the
targets cannot always cut. More worlds per candidate should narrow the set, which this page does not
measure; 16 keeps a calibration to minutes.

## The United States: `united-states.toml`

The same world and ranges, against [public moments for 2024](../data/README.md): crude birth and death
rates and the share of people aged 65 or more from the World Bank, and shares of household net worth
from the Federal Reserve's Distributional Financial Accounts. Seeds 1 to 16. A country is one world, so
the test asks whether the United States could be one more world of a candidate.

**The data are consistent with 1 of 447 candidates, and only barely.** That candidate, shortest life 65,
longest 147, last fertile age 31 and sight 2, sits at the edge of extinction: 7 of its 16 worlds die
out. With 9 survivors the test has little power, and its statistic, 33.17, falls just under the critical
value of 33.2. A set of one candidate cannot say how far it reaches, so no setting is identified.

| Setting | Estimate | 95% set | Identified |
| --- | ---: | ---: | --- |
| `lifespan.0` | 83 | 65 | no: the set holds only 65 |
| `lifespan.1` | 101 | 147 | no: the set holds only 147 |
| `fertility.1` | 41 | 31 | no: the set holds only 31 |
| `vision.1` | 9 | 2 | no: the set holds only 2 |

| Moment | Role | United States | Model | 95% interval | Inside |
| --- | --- | ---: | ---: | ---: | --- |
| `death_rate` | target | 0.00900 | 0.01077 | ± 0.00165 | in the set only |
| `birth_rate` | target | 0.01060 | 0.01488 | ± 0.00350 | in the set only |
| `top_tenth_share` | target | 0.65910 | 0.53740 | ± 0.03767 | no |
| `elderly_share` | target | 0.17929 | 0.25627 | ± 0.02569 | in the set only |
| `bottom_half_share` | held out | 0.02588 | 0.10908 | ± 0.01677 | no |
| `top_hundredth_share` | held out | 0.28304 | 0.10685 | ± 0.02431 | no |

**The model fits badly.** At the estimate, the point of least objective, every moment misses: the
richest tenth holds 54% of all wealth where American households' holds 66%, a quarter of the people are
65 or older against 18%, and both births and deaths run too high. The held-out moments miss everywhere
in the set: the poorer half holds 11% where American households' holds 2.6%, and the richest hundredth
11% against 28%. Even the one candidate in the set misses the richest tenth's share on its own; it
passes the joint test because, with 9 survivors, its critical value is 33.2, where a candidate with 13
needs 19.4.

## What this does not show

- That the model describes the United States. Every moment misses at the estimate, three of six miss
  everywhere in the set, and matching all six would still be six numbers.
- That sight can be calibrated. No target moves measurably with it, and in the probe only sight 2
  moved any metric, and only just beyond its margin.
- Anything about money, firms or governments, which this world leaves out. Its wealth is food on hand,
  never negative, and owned by people rather than households; its years are ticks. The
  [data notes](../data/README.md) list the differences.
- Industry. Where people can open firms, industry takes off at a random tick, as the
  [study of firms](../experiments/README.md) shows, so a moment over a fixed window would measure when
  it took off. Calibrating firms needs moments that allow for that.
- A global optimum. The search is local from three starts, its objective is noisy, and the set is
  only as wide as the candidates that were run.

## The file

```toml
version = 1
name = "united-states"      # used in reports
data = "../data/moments.toml" # a moments file, relative to this one; or a [truth] instead
ticks = 500                 # length of every world
settle = 250                # ticks before the first that counts
every = 5                   # ticks between observations
seed = 1                    # first of the seeds every candidate runs on
replications = 16           # worlds per candidate, at least 2
design = 16                 # points of the Latin hypercube
starts = 3                  # of which the best start a search; 3 unless given

[world]                     # as in an experiment file; a range to estimate must be given here
lifespan = [60, 100]

[[parameters]]              # whole-number settings, up to 8
setting = "lifespan.0"      # a setting, a dotted path into a table, or an element of a range
low = 50
high = 100

[[moments]]                 # up to 16; at least one target
metric = "death_rate"       # a metric the world gives a meaning
data = "us_death_rate"      # its entry in the data file
held_out = false            # true keeps it out of the search
```

With a `[truth]` table of `seed`, `replications`, and `values` for every parameter, the data are the
means of those worlds instead, on seeds that must not overlap the search's. A file is refused when a
metric has no meaning in the world, when a target never varies, when the truth is out of range, or when
most of the truth's worlds die out.

