# sugarscape for Python

Run artificial economies, change them, and compare them over many seeds. The simulation runs in Rust
and gives the same history for the same seed on any number of threads; results are `pandas` tables and
`NumPy` arrays. Works offline. Needs Python 3.11 and, until there are published wheels, Rust 1.90.

```sh
git clone https://github.com/mw2000/sugarscape && cd sugarscape
pip install './crates/python[plot]'
```

Extras are `plot` (matplotlib), `parquet` (pyarrow), `rl` (Gymnasium, `PettingZoo`), and `train`.

## One economy

```python
import sugarscape as ss

economy = ss.Economy(
    seed=42,
    agents=400,
    spice=[1, 4],
    lifespan=[60, 100],
    fertility=[12, 50],
    inheritance=True,
    cash=100_000,
    market={"rounds": 8},
    government={"transfer": 200_000, "income_tax": [[0, 2_500]]},
)
economy.run(250)

economy.history(["population", "gini", "sugar_price"])  # one row per tick
economy.agents()  # one row per living person
economy.land, economy.treasury, economy.world  # goods on the map, money, settings

keep, abolish = economy.fork(), economy.fork().enact(income_tax=[])
keep.run(100), abolish.run(100)  # the same past, another policy

ruin = keep.fork().intervene(ss.DestroyCapital(5_000), ss.Lending(interest=100)).run(50)
ruin.replay().fingerprint == ruin.fingerprint  # forks of forks repeat from the founding
```

`ss.Policy`, `ss.Inheritance`, `ss.Regrowth`, `ss.Trade`, `ss.Productivity`, `ss.Automation`,
`ss.Entry`, `ss.Lending`, and `ss.DestroyCapital` are the changes a running economy can take. Everything else, such
as the map, traits, or which institutions exist, shaped the world from its founding and needs a new one.

Settings have the names of `[world]` in an [experiment file][experiments]. `help(ss.World)`,
`help(ss.Government)`, `help(ss.Market)`, `help(ss.Industry)`, and `help(ss.Credit)` explain them,
and `ss.defaults()` lists their defaults. Rates are in basis points: 10,000 is one hundred percent.
`python -m pydoc sugarscape` prints the reference of every class and function from their docstrings.

## Many economies

```python
results = ss.experiment(
    {"agents": 400},
    parameters={"vision": [[1, 1], [1, 10]], "torus": [True, False]},
    ticks=200,
    replications=30,
    metrics=["population", "gini"],
)
results.summary()  # means, paired differences from the first arm, 95% intervals
results.plot("gini")
results.data  # one row per arm, seed, and tick
```

`arms` names versions one by one, `"government.transfer"` reaches into an institution, and `branch`
gives all arms of a seed a common past. From the branch an arm takes the settings in which it differs,
if a running world can take them, and `shocks` and `interventions` by tick after that; arms that agree
up to a tick share their past up to it.

A world is one observation. Its people and ticks depend on each other, so every interval is over worlds.
Statistics that do not exist, such as the Gini coefficient of nobody, are missing; `worlds` and `pairs`
in a summary say how many were left. Where worlds die out, differences describe joint survivors.
`p` tests each difference against zero, and `p_holm` adjusts it by Holm's method for every difference in
the summary; the intervals are not adjusted.

[`ss.METRICS`][metrics] lists what is observed. `Results.data` is an ordinary data frame, so Polars, `DuckDB`,
and anything that reads Parquet or CSV can take it. The [notebooks][notebooks] use it to answer questions from inequality to credit.

## Which settings matter

```python
factors = {"wealth": (5, 50), "regrowth": (1, 4), "capacity": (4, 8), "agents": (100, 800)}
design = ss.sobol(factors, 256)  # or ss.morris(factors, 20), ss.latin(factors, 100)
outputs = design.run(metric="gini", ticks=300, window=100, replications=4)
design.analyze(outputs)  # first-order and total indices with 95% bootstrap intervals
```

A design spreads points over the ranges of some settings and runs each on the same seeds, so luck
does not separate points. Each point's output is the mean over worlds of `metric`, each world first
averaged over its last `window` ticks to leave out a burn-in; `extinct` counts the worlds without
people, which have no inequality and leave `worlds`, and `analyze` refuses a point that no world
measured. A Latin hypercube gives rank correlations, Morris screening the mean, mean absolute, and
spread of each setting's elementary effects across its whole range, and Sobol indices the shares of
variance a setting explains alone and with all others. Ranges with whole-number ends are rounded. The
samplers are deterministic in their seed and give each setting draws of its own. On functions whose
answers are known they recover Morris's slopes exactly and cover Ishigami's indices; the [metrics
crate][metrics] reports how often their intervals cover over thousands of tests.

[experiments]: https://github.com/mw2000/sugarscape/tree/main/experiments
[metrics]: https://github.com/mw2000/sugarscape/blob/main/crates/metrics/README.md
[notebooks]: https://github.com/mw2000/sugarscape/tree/main/notebooks

## Calibration

```python
found = ss.calibrate("calibration/recovery.toml")  # as `sugarscape calibrate`
found.parameters  # estimates, 95% confidence sets, and which settings the moments cannot identify
found.moments  # targets and held-out moments against the data, with 95% intervals over worlds
```

A file names settings to estimate and moments to match, from a moments file or a known truth. The
[calibration notes][calibration] describe the method, the file, and what it found for the United States.
Matching some moments does not show that a model describes a real economy.

[calibration]: https://github.com/mw2000/sugarscape/blob/main/calibration/README.md

## Published models

`Exchange`, `Segregation`, and `Sugarscape`, the last by the rules of Epstein and Axtell's book, are models with
known answers, and `gini` measures any whole numbers. The [notes][models] compare them with the literature.

[models]: https://github.com/mw2000/sugarscape/blob/main/models/README.md

## Reinforcement learning

`pip install './crates/python[rl]'` adds batches of worlds whose people or government are controlled from
outside. Nothing calls back into Python once per agent.

| Class | Interface | Who decides |
| --- | --- | --- |
| `ForagerEnv`, `ForagerVectorEnv` | Gymnasium | one agent; the others follow the built-in rule |
| `SocietyEnv` | `PettingZoo` parallel | every living agent, including children |
| `PlannerEnv`, `PlannerVectorEnv` | Gymnasium | a government, once per assessment period |
| `Worlds` | arrays | every living agent in many worlds |

```python
import numpy as np
from sugarscape import Worlds

worlds = Worlds({"width": 50, "height": 50, "agents": 400}, seeds=range(64), workers=4)
for _ in range(100):
    observations, open_paths = worlds.observe()  # one row per living agent, in every world
    paths = np.zeros(len(observations), dtype=np.int64)  # 0 stays, -1 follows the built-in rule
    rewards, alive = worlds.step(paths)  # one entry per row that acted
```

Rows are in order of world, then identity; `offsets()` and `identities()` say whose they are.
The [learning crate](https://github.com/mw2000/sugarscape/blob/main/crates/learning/README.md) defines the
columns, path numbers, rewards, and social objectives. `blocks`, `reach`, `reward`, `thrifts`, and
`markups` choose among them. `state()` of a `SocietyEnv` is the planner's view, for centralized
training.

- A closed path means staying home. `action_mask` marks the open ones.
- Environments number a decision as `path + paths * terms of trade`; `Actions` converts.
- `possible_agents` exists only in worlds without births. Wrappers that need it
  cannot handle a growing population; use `Worlds` for that.
- Vector environments reset on the step after an episode ends.
- `render_mode="rgb_array"` makes `render()` return the world as an array of rows, columns, and
  red, green, and blue, 8 pixels per cell, with a forager in red; a vector environment returns one
  per world. `Worlds.frame(world, scale, focus)` paints any world. Painting reads the state and
  never changes a history. The [view crate](https://github.com/mw2000/sugarscape/blob/main/crates/view/README.md)
  explains the colors.
- Prices of the last tick are not in a snapshot, so after `load` observations show them as
  zero until the next tick.

`trace()` writes spans as JSON lines to stderr, chosen by `RUST_LOG`.

`python check.py PATH_TO_SUGARSCAPE_BINARY` checks all of this against hand-run worlds, the checkers of
Gymnasium and `PettingZoo`, and the files of the command line. `examples/` holds the learned baselines
reported in the notes on the experiments.
