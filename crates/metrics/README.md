# sugarscape-metrics

Observations of an economy. Nothing here feeds back into a simulation.

Wealth is the sum of an agent's sugar and spice, in units and without prices. It leaves out
money and the ownership of firms.
For sorted survivor holdings `x_1 <= ... <= x_n` with sum `T` and mean `m`:

- `gini` is `sum_{i<j} (x_j - x_i) / (n T)`: 0 when equal, `(n - 1) / n` when one agent holds all.
- `theil` is `(1/n) sum (x/m) ln(x/m)`, with zero holdings contributing zero.
- `bottom_half_share` is the Lorenz curve at one half, splitting the middle agent of an odd `n`.
- `p10_wealth` and `p90_wealth` interpolate linearly between order statistics.
- `poverty_rate` is the share holding less than half the median, a relative measure.
- `welfare` is the mean of `(sugar^a * spice^b)^(1/(a+b))` with metabolisms `a` and `b`; with
  sugar alone it equals the holding.
- `mean_cash` and `cash_gini` describe money alone. No figure adds money to goods.
- `sugar_price` and `spice_price` are the tick's auction revenue per unit sold, before tax. They
  are zero when nothing was sold, which is not a price.
- `employment_rate` is workers over the population that started the tick, and `mean_wage` the
  money paid per worker. `mean_capital` counts firms' capital in units of their own goods, per
  person, and mixes both goods.
- `persistence` is Spearman's rank correlation, over agents with parents, between the wealth of
  both parents at the birth and the agent's wealth now. High means low mobility. It is not
  adjusted for age, and is zero when either side is constant.
- `death_rate` is the tick's deaths over the population that started the tick, and `birth_rate` its
  births over the same population: survivors plus deaths minus births, at least one. Both are per
  person and tick; public crude rates are per thousand people and year.
- `top_tenth_share` and `top_hundredth_share` are `1 - L(0.9)` and `1 - L(0.99)` on the Lorenz curve
  of holdings: what the richest `n / 10` or `n / 100` people hold, over `T`. When that is not a whole
  number of people, the richest person outside counts with the fraction that is left, so the shares
  are exact for any `n` and never below 1/10 and 1/100. They do not exist when nobody holds anything.
- `elderly_share` is the fraction of survivors at least 65 ticks old, the threshold of public
  statistics on ages when a tick is read as a year.

Sums and differences are exact integers; only the final ratios are floating
point. In files an empty population reports zeros, which are not a distribution, so
`population` must be read beside every inequality figure. `Metrics::column`, and so Python, marks
such statistics as not a number. The dead leave the
sample: falling inequality can mean that the poor died. Holdings are never negative, unlike the net
worth of real households, so the shares of the poor are bounded below by zero.

`Metrics::meaningful` names the columns that a world's settings give a meaning: no births or birth
rate without fertility, no prices without a market, no taxes without a government, no wages without
firms, no debt without a bank, no spice without spice. Python shows only those unless asked for
others. Files keep every column, at zero, so that all files share one layout.

`Paired` estimates a mean difference over matched runs with a 95% Student t
interval and the two-sided p-value of a zero difference, from the regularized
incomplete beta function. It assumes independent pairs. `Paired::holm` adjusts
the p-values of one family of tests by Holm's step-down method (1979), so the
chance of any false rejection among them stays at most the chosen level; the
intervals are not adjusted.

## Sensitivity analysis

Designs give points in the unit cube, where zero is the bottom of a factor's range and one its
top; the caller maps them onto settings. Every design is keyed by a seed under
`Purpose::Design`, and every bootstrap under `Purpose::Bootstrap`, so a study gives the same
points on any machine.

- `Latin` is a Latin hypercube ([McKay, Beckman and Conover, 1979](https://doi.org/10.2307/1268522)):
  each factor's range is cut into as many strata as there are points, each stratum holds one
  point, and strata are paired across factors at random.
- `Morris` builds trajectories that move one factor at a time by `levels / (2 (levels - 1))`
  ([Morris, 1991](https://doi.org/10.1080/00401706.1991.10484804)). `analyze` reports the mean
  elementary effect, the mean absolute effect `mu*` of
  [Campolongo, Cariboni and Saltelli (2007)](https://doi.org/10.1016/j.envsoft.2006.10.004),
  and their standard deviation, on the scale of a factor's whole range. It divides by the move
  actually made, so settings that take whole numbers can round the design.
- `Sobol` estimates first-order and total indices from two independent uniform samples `A` and
  `B` and the mixed samples `AB_i`, at `samples * (factors + 2)` runs, with the estimators of
  [Saltelli and others (2010)](https://doi.org/10.1016/j.cpc.2009.09.018): Saltelli's for first
  order and Jansen's for total. Outputs are measured from their mean first, which leaves the
  indices unchanged and keeps the first-order estimator's error from growing with the mean.
  Intervals are 95% percentile bootstraps over the rows.

Outputs must be finite. A design refuses one that is not, and Sobol refuses an output that never
varies, because no share of its variance exists. Choose an outcome that every world has, or
handle extinct worlds before the analysis. On Ishigami's function and Sobol's g-function with
drawn coefficients, DST finds the 95% intervals covering the true indices 94.2% of the time for
first order and 93.8% for total, over 14,118 indices from 512 to 4,096 samples. That was measured
once on seeds 1 to 4000 of `sim` with every case running the Sobol check.
