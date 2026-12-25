# sugarscape for Python

Batches of worlds for reinforcement learning. The native module steps worlds
in Rust and returns `NumPy` arrays; the interpreter lock is released meanwhile,
and nothing calls back into Python once per agent. Needs Python 3.11 and, to
build, Rust 1.90.

```sh
pip install ./crates/python            # or: maturin develop --release
pip install './crates/python[train]'   # with Stable-Baselines3, for the examples
```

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

`config` takes the keys of `[world]` in an experiment file. Rows are in order
of world, then identity; `offsets()` and `identities()` say whose they are.
The [learning crate](../learning/README.md) defines the columns, path numbers,
rewards, and social objectives. `blocks`, `reach`, `reward`, `thrifts`, and
`markups` choose among them. `state()` of a `SocietyEnv` is the planner's view, for centralized
training.

Things to know:

- A closed path means staying home. `action_mask` marks the open ones.
- Environments number a decision as `path + paths * terms of trade`; `Actions` converts.
- `possible_agents` exists only in worlds without births. Wrappers that need it
  cannot handle a growing population; use `Worlds` for that.
- Vector environments reset on the step after an episode ends.
- `snapshot` returns the bytes that the command line writes, and `load` takes them.
  Prices of the last tick are not in a snapshot, so observations show them as
  zero until the next tick.
- `trace()` writes spans as JSON lines to stderr, chosen by `RUST_LOG`.

`python check.py PATH_TO_SUGARSCAPE_BINARY` runs the Gymnasium and `PettingZoo`
checkers and compares states with the command line's. `examples/` holds the
baselines reported in [`experiments/`](../../experiments/README.md).
