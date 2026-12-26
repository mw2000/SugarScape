# Calibration

**On data it generated itself, the calibration finds all four settings within two standard errors of the
truth. On the United States in 2024 it matches the birth and death rates, but no setting brings wealth
nearly as close to the top as it is there, and both held-out moments miss.** Matching a few moments would
not show that the model describes a real economy, and here it does not even match them.

```sh
target/release/sugarscape calibrate calibration/recovery.toml        # 195 s on 4 threads
target/release/sugarscape calibrate calibration/united-states.toml   #  95 s on 4 threads
```

```python
import sugarscape as ss

found = ss.calibrate("calibration/recovery.toml")
found.parameters, found.moments, found.effects, found.evaluations
```

The [notebook](../notebooks/12_calibration.ipynb) draws both. Every number on this page comes from the two
commands above at the commit that last changed it, model version 9.

## The method

The simulated method of moments: find the settings whose worlds, on average, look like the data. A
*moment* is one metric averaged over a world's ticks after `settle`; the metrics crate's README defines
each. Every candidate runs on the same `replications` seeds from `seed`, so that two candidates differ by
their settings and not by luck. A Latin hypercube of `design` points comes first, then a compass search
on whole numbers from its best `starts` points; the search moves one setting at a time, then two at a
time where one setting trades against another, and halves its steps until steps of one improve nothing.
The objective weighs every target by one over its variance between worlds, averaged over the design.

A world is one observation. Its people and its ticks depend on each other, so every spread here is
between worlds, and a country is one world. Statistics describe the worlds that survive, as the data
describe an economy that did; a candidate where most of its worlds die out has no objective. The
crate's [README](../crates/experiments/README.md) gives the standard errors.

A setting is **not identified** when no target moves measurably as it changes, in paired worlds a fifth
of its range to either side of the estimate, or when its 95% interval is wider than its range. A star
marks an estimate on the edge of its range, where the minimum may lie beyond it and the error does not
apply. *Held-out* moments take no part in the search; the report says whether the data fall in the 95%
interval that they would if the model at the estimate had made them.

## Recovery: `recovery.toml`

A world with mixed founder ages, inheritance, and four settings to find. The data are means over the 32
worlds of seeds 1001 to 1032 at a known truth; the search uses seeds 1 to 16.

| Setting | Range | Truth | Estimate | Standard error | Identified |
| --- | --- | ---: | ---: | ---: | --- |
| `lifespan.0`, the shortest life | 50–100 | 70 | 69 | 1.42 | yes |
| `lifespan.1`, the longest life | 101–160 | 120 | 116 | 3.55 | yes |
| `fertility.1`, the last fertile age | 25–60 | 45 | 45 | 0.58 | yes |
| `vision.1`, the farthest sight | 1–10 | 6 | 9 | 1.67 | yes |

| Moment | Role | Data | Model | 95% interval | Inside |
| --- | --- | ---: | ---: | ---: | --- |
| `death_rate` | target | 0.01209 | 0.01226 | ± 0.00068 | yes |
| `birth_rate` | target | 0.01298 | 0.01298 | ± 0.00023 | yes |
| `top_tenth_share` | target | 0.45801 | 0.45855 | ± 0.01307 | yes |
| `bottom_half_share` | target | 0.16044 | 0.15979 | ± 0.00818 | yes |
| `top_hundredth_share` | held out | 0.10734 | 0.10426 | ± 0.00525 | yes |
| `elderly_share` | held out | 0.21903 | 0.19120 | ± 0.01512 | no |

All four estimates lie within two standard errors of the truth, vision at 1.8. The search ran 562
candidates. The objective is 0.022 at the estimate and 0.142 at the truth on the same seeds: the search
found a point that fits these 16 worlds better than the truth does, which is what noise in 16 worlds
allows, and why the fits of the targets flatter the estimate. Held-out moments are not selected on.
The share of people aged 65 or more misses: settings that match all four targets can still get the
ages wrong, and the targets alone would not reveal it.

**The truth was moved once.** The first truth, 70 to 130 years with fertility to 40, lies where some
worlds nearly die out and regrow: one of its 32 data worlds averaged 9 people after tick 250. Its
moments were heavy tailed, the two sets of seeds disagreed on the birth rate by three standard errors,
and with 32 worlds per candidate the search settled on vision 3 against a truth of 6, with a standard
error of 0.41. Calibrating into such a region needs many more worlds
than 16, or moments that do not average over a collapse.

## The United States: `united-states.toml`

The same world and ranges, against [public moments for 2024](../data/README.md): crude birth and death
rates from the World Bank, and shares of household net worth from the Federal Reserve's Distributional
Financial Accounts. Seeds 1 to 16.

| Setting | Estimate | Standard error | Identified |
| --- | ---: | ---: | --- |
| `lifespan.0` | 99 | 2.07 | yes |
| `lifespan.1` | 101* | | no: no target moves measurably |
| `fertility.1` | 32 | | no: most worlds die out next to the estimate |
| `vision.1` | 8 | | no: no target moves measurably |

| Moment | Role | United States | Model | 95% interval | Inside |
| --- | --- | ---: | ---: | ---: | --- |
| `death_rate` | target | 0.00900 | 0.01026 | ± 0.00228 | yes |
| `birth_rate` | target | 0.01060 | 0.01040 | ± 0.00150 | yes |
| `top_tenth_share` | target | 0.65910 | 0.52751 | ± 0.05748 | no |
| `bottom_half_share` | target | 0.02588 | 0.10416 | ± 0.04213 | no |
| `top_hundredth_share` | held out | 0.28304 | 0.11587 | ± 0.03507 | no |
| `elderly_share` | held out | 0.17929 | 0.35078 | ± 0.04143 | no |

**The model fits badly.** Its richest tenth holds 53% where American households' holds 66%, and its
poorer half 10% where theirs holds 2.6%. The richest hundredth, held out, holds 12% against 28%, and a
third of its people are 65 or older against 18%. The search gets closest to American wealth
concentration at the edge of extinction: 13 of the 16 worlds survive at the estimate, and most die out
when fertility ends seven years earlier, so concentration here is partly the selection of the few worlds
that survive. The longest life sits on the edge of its range. Births and deaths match within their wide
intervals, which says little, because births and deaths balance in any world that neither grows nor dies.

## What this does not show

- That the model describes the United States. It misses four of six moments, and matching all six would
  still be six numbers.
- Anything about money, firms or governments, which this world leaves out. Its wealth is food on hand,
  never negative, and owned by people rather than households; its years are ticks. The
  [data notes](../data/README.md) list the differences.
- Industry. Where people can open firms, industry takes off at a random tick, as the
  [study of firms](../experiments/README.md) shows, so a moment over a fixed window would measure when
  it took off. Calibrating firms needs moments that allow for that.
- A global optimum. The search is local from three starts, and its objective is noisy.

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
