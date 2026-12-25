"""Compare a learned tax policy with the best fixed one, before and after agents adapt.

1. One agent learns how much to value money while taxes differ between worlds (PPO). Then
   everyone adopts what it learned.
2. In each society, the old one and the adapted one, every fixed policy is tried on selection
   seeds, and a planner learns to set the same instruments each period (PPO).
3. All are scored on evaluation seeds that nothing was chosen on.
"""

from __future__ import annotations

import argparse
import itertools
import json
from functools import partial
from typing import TYPE_CHECKING

import numpy as np
import torch
from stable_baselines3 import PPO
from stable_baselines3.common.env_util import make_vec_env
from stable_baselines3.common.vec_env import SubprocVecEnv

from sugarscape import OBJECTIVES, Actions, ForagerEnv, PlannerEnv, PlannerVectorEnv

if TYPE_CHECKING:
    from collections.abc import Callable

WORLD = {
    "width": 40,
    "height": 40,
    "agents": 256,
    "spice": [1, 4],
    "lifespan": [60, 100],
    "fertility": [12, 50],
    "inheritance": True,
    "cash": 100_000,
    "market": {"rounds": 4},
    "government": {"transfer": 200_000},
}
CHOICES = {
    "income_tax": [[], [[0, 1_000]], [[0, 2_500]], [[0, 5_000]]],
    "wealth_tax": [0, 100, 500],
    "estate_tax": [0, 5_000, 10_000],
    "sales_tax": [0, 1_000, 3_000],
}
PERIODS = 30
THRIFTS = (1, 2, 4, 8, 16)
SELECTION, EVALUATION = 11, 22
WORLDS = 100
STUDENT_T = 1.984  # 95%, 99 degrees of freedom


class Adapted:
    """Everyone moves by the built-in rule and values money as the trained agent does."""

    def __init__(self, model: PPO) -> None:
        """Keep only what acting needs."""
        self.policy = model.policy
        self.actions = Actions(1, THRIFTS, moves=False)

    def __call__(self, seen: np.ndarray, _: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        """Decide for every living agent at once."""
        if len(seen) == 0:
            return self.actions.decode(np.zeros(0, dtype=np.int64))
        return self.actions.decode(self.policy.predict(seen, deterministic=True)[0])


def options(objective: str, inhabitants: Adapted | None) -> dict:
    """Describe the planner's problem."""
    blocks = () if inhabitants is None else ("own", "public")
    return {
        "choices": CHOICES,
        "objectives": {objective: 1.0},
        "periods": PERIODS,
        "inhabitants": inhabitants,
        "blocks": blocks,
    }


def country(problem: dict) -> PlannerEnv:
    """Prepare one planner's world in a worker process, which shares the machine with others."""
    torch.set_num_threads(1)
    return PlannerEnv(WORLD, **problem)


def adapt(steps: int, seed: int) -> Adapted:
    """Let one agent learn its thrift among rule-followers, in worlds with different taxes."""
    random = np.random.default_rng(seed)

    def taxpayer() -> ForagerEnv:
        taxes = {field: values[random.integers(len(values))] for field, values in CHOICES.items()}
        world = WORLD | {"government": WORLD["government"] | taxes}
        return ForagerEnv(world, ticks=100, thrifts=THRIFTS, moves=False, blocks=("own", "public"))

    envs = make_vec_env(taxpayer, n_envs=32, seed=seed)
    model = PPO("MlpPolicy", envs, n_steps=128, batch_size=512, seed=seed, device="cpu")
    return Adapted(model.learn(steps))


def score(decide: Callable, seed: int, worlds: int, problem: dict) -> np.ndarray:
    """Return every objective, averaged over the periods, for each world."""
    env = PlannerVectorEnv(WORLD, worlds, workers=4, **problem)
    seen, _ = env.reset(seed=seed)
    total = np.zeros((worlds, len(OBJECTIVES)))
    empty = np.array([-1.0 if name == "poverty" else 0.0 for name in OBJECTIVES])
    extinct = np.zeros(worlds, dtype=bool)
    for _ in range(PERIODS):
        seen, _, terminated, _, infos = env.step(decide(seen))
        # The environment replaces a world that died out. Here it stays empty.
        total += np.where(extinct[:, None], empty, infos["objectives"])
        extinct |= terminated
    return total / PERIODS


def always(policy: np.ndarray, seen: np.ndarray) -> np.ndarray:
    """Set the same policy in every world."""
    return np.tile(policy, (len(seen), 1))


def main() -> None:
    """Run the study and print one table per society."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--objective", default="equality_adjusted", choices=OBJECTIVES)
    parser.add_argument("--agent-steps", type=int, default=400_000)
    parser.add_argument("--planner-steps", type=int, default=60_000)
    parser.add_argument("--seed", type=int, default=1)
    arguments = parser.parse_args()
    torch.set_num_threads(1)
    column = OBJECTIVES.index(arguments.objective)
    counts = [range(len(values)) for values in CHOICES.values()]
    grid = [np.array(policy) for policy in itertools.product(*counts)]

    for society in ("rule", "adapted"):
        adapted = adapt(arguments.agent_steps, arguments.seed) if society == "adapted" else None
        problem = options(arguments.objective, adapted)
        print(f"\nsociety: {society}", flush=True)
        fixed = [score(partial(always, policy), SELECTION, 20, problem) for policy in grid]
        best = grid[int(np.argmax([values[:, column].mean() for values in fixed]))]
        envs = make_vec_env(
            partial(country, problem), 8, seed=arguments.seed, vec_env_cls=SubprocVecEnv
        )
        planner = PPO(
            "MlpPolicy",
            envs,
            n_steps=120,
            batch_size=240,
            gamma=0.97,
            seed=arguments.seed,
            device="cpu",
        )
        planner.learn(arguments.planner_steps)
        envs.close()

        policies = {
            "no tax": partial(always, grid[0]),
            "best fixed": partial(always, best),
            "learned": lambda seen, planner=planner: planner.predict(seen, deterministic=True)[0],
        }
        named = {field: values[i] for (field, values), i in zip(CHOICES.items(), best, strict=True)}
        print(f"best fixed: {json.dumps(named)}")
        print(f"{'':12}" + "".join(f"{name:>22}" for name in OBJECTIVES))
        results = {name: score(p, EVALUATION, WORLDS, problem) for name, p in policies.items()}
        for name, values in results.items():
            difference = values - results["best fixed"]
            margin = STUDENT_T * difference.std(axis=0, ddof=1) / WORLDS**0.5
            cells = zip(values.mean(axis=0), difference.mean(axis=0), margin, strict=True)
            texts = [f"{mean:.3f} {gap:+.3f}±{edge:.3f}" for mean, gap, edge in cells]
            print(f"{name:12}" + "".join(f"{text:>22}" for text in texts), flush=True)


if __name__ == "__main__":
    main()
