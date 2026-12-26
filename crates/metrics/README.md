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
- `death_rate` is the tick's deaths over the population that started the tick.

Sums and differences are exact integers; only the final ratios are floating
point. In files an empty population reports zeros, which are not a distribution, so
`population` must be read beside every inequality figure. `Metrics::column`, and so Python, marks
such statistics as not a number. The dead leave the
sample: falling inequality can mean that the poor died.

`Paired` estimates a mean difference over matched runs with a 95% Student t
interval. It assumes independent pairs and does not correct for looking at
several outcomes.
