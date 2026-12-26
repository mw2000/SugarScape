"""Compare a learned tax policy with the best fixed one, in societies that respond to it or do not.

1. Citizens learn terms of trade in worlds with different taxes (see `citizens.py`).
2. In each of three societies, every fixed policy is tried on selection seeds, and a planner learns
   to set the same instruments each period (PPO). The societies follow the built-in rule, the
   learned strategy, and the learned strategy without knowing the tax rates.
3. All are scored on evaluation seeds that nothing was chosen on. The policy that is best for the
   blind is also imposed on those who respond, to see what ignoring the response costs.

Before that, `behave` shows how each society trades with and without a high income tax.
"""

from __future__ import annotations

import argparse
import itertools
import json
from functools import partial
from typing import TYPE_CHECKING

import numpy as np
import torch
from citizens import BLOCKS, EARNED, FEATURES, PRICES, Citizens, learn
from stable_baselines3 import PPO
from stable_baselines3.common.env_util import make_vec_env
from stable_baselines3.common.vec_env import SubprocVecEnv

from sugarscape import OBJECTIVES, PlannerEnv, PlannerVectorEnv, Worlds

if TYPE_CHECKING:
    from collections.abc import Callable

WORLD = {
    "width": 40,
    "height": 40,
    "agents": 256,
    "spice": [1, 4],
    "ties": "index",
    "lifespan": [60, 100],
    "fertility": [12, 50],
    "inheritance": True,
    "cash": 100_000,
    "market": {"rounds": 4},
    "government": {"transfer": 200_000},
}
CHOICES = {
    "income_tax": [[], [[0, 2_500]], [[0, 5_000]], [[0, 9_000]]],
    "wealth_tax": [0, 100, 500, 2_000],
    "estate_tax": [0, 5_000, 10_000],
    "sales_tax": [0, 3_000, 10_000],
}
PERIODS = 30
PERIOD = 10  # ticks, the default of a government
SELECTION, EVALUATION, BEHAVIOR = 11, 22, 33
WORLDS = 100
STUDENT_T = 1.984  # 95%, 99 degrees of freedom


def options(objective: str, inhabitants: Citizens | None) -> dict:
    """Describe the planner's problem."""
    blocks = () if inhabitants is None else BLOCKS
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


def margin(differences: np.ndarray) -> np.ndarray:
    """Return the 95% margin of the mean over worlds."""
    return STUDENT_T * differences.std(axis=0, ddof=1) / WORLDS**0.5


def trade(inhabitants: Citizens | None, taxes: dict) -> tuple[np.ndarray, np.ndarray]:
    """Return units sold per head and tick, and the mean markup, in the later half of each world.

    Units are income before tax at the last mean price, so they are an approximation. Assessments
    at which either good had no price are left out.
    """
    config = WORLD | {"government": WORLD["government"] | taxes}
    seeds = range(BEHAVIOR * 1_000, BEHAVIOR * 1_000 + WORLDS)
    worlds = Worlds(config, seeds, blocks=BLOCKS, workers=4)
    sold, asked, heads, present = (np.zeros(WORLDS) for _ in range(4))
    ticks = PERIODS * PERIOD
    for tick in range(ticks):
        seen, open_paths = worlds.observe()
        actions = (np.full(len(seen), -1),)
        if inhabitants is not None:
            actions = inhabitants(seen, open_paths)
        if tick >= ticks // 2:
            home = np.repeat(np.arange(WORLDS), np.diff(worlds.offsets()))
            heads += np.bincount(home, minlength=WORLDS)
            if inhabitants is not None:
                asked += np.bincount(home, actions[2] / 10_000, minlength=WORLDS)
            if tick % PERIOD == PERIOD - 1:
                # Income since the last assessment, which was as many ticks ago.
                prices = np.expm1(seen[:, PRICES])
                priced = prices.min(axis=1) > 0
                units = np.expm1(seen[priced, EARNED]) / prices[priced].mean(axis=1) / (PERIOD - 1)
                sold += np.bincount(home[priced], units, minlength=WORLDS)
                present += np.bincount(home[priced], minlength=WORLDS)
        worlds.step(*actions)
    return sold / np.maximum(present, 1), asked / np.maximum(heads, 1)


def behave(societies: dict[str, Citizens | None]) -> None:
    """Print how a 90% income tax changes what each society sells and asks."""
    for society, inhabitants in societies.items():
        free, asked = trade(inhabitants, {})
        taxed, asked_taxed = trade(inhabitants, {"income_tax": [[0, 9_000]]})
        change = 100 * (taxed - free) / free.mean()
        print(
            f"{society:12}markup {asked.mean():.2f} -> {asked_taxed.mean():.2f}, sales per head "
            f"{free.mean():.3f} {change.mean():+.1f}%±{margin(change):.1f}",
            flush=True,
        )


def compare(results: dict[str, np.ndarray], baseline: str) -> None:
    """Print means, and paired differences from a baseline with 95% margins."""
    print(f"{'':16}" + "".join(f"{name:>22}" for name in OBJECTIVES))
    for name, values in results.items():
        difference = values - results[baseline]
        cells = zip(values.mean(axis=0), difference.mean(axis=0), margin(difference), strict=True)
        texts = [f"{mean:.3f} {gap:+.3f}±{edge:.3f}" for mean, gap, edge in cells]
        print(f"{name:16}" + "".join(f"{text:>22}" for text in texts), flush=True)


def main() -> None:
    """Run the study and print one table per society."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--objective", default="equality_adjusted", choices=OBJECTIVES)
    parser.add_argument("--generations", type=int, default=150)
    parser.add_argument("--planner-steps", type=int, default=60_000)
    parser.add_argument("--seed", type=int, default=1)
    arguments = parser.parse_args()
    column = OBJECTIVES.index(arguments.objective)
    counts = [range(len(values)) for values in CHOICES.values()]
    grid = [np.array(policy) for policy in itertools.product(*counts)]

    strategy = learn(WORLD, CHOICES, generations=arguments.generations, seed=arguments.seed)
    for name, row in zip(("ln(thrift)", "ln(1 + markup)"), strategy, strict=True):
        print(f"{name:16}", *(f"{f} {x:+.2f}" for f, x in zip(FEATURES, row, strict=True)))
    societies = {
        "rule": None,
        "blind": Citizens(strategy, blind=True),
        "responsive": Citizens(strategy),
    }
    behave(societies)
    torch.set_num_threads(1)
    best_for_blind, blind_scores = None, None
    for society, inhabitants in societies.items():
        problem = options(arguments.objective, inhabitants)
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
        if society == "blind":
            best_for_blind = best
        if society == "responsive":
            policies["best for blind"] = partial(always, best_for_blind)
        named = {field: values[i] for (field, values), i in zip(CHOICES.items(), best, strict=True)}
        print(f"best fixed: {json.dumps(named)}")
        results = {name: score(p, EVALUATION, WORLDS, problem) for name, p in policies.items()}
        compare(results, "best fixed")
        if society == "blind":
            blind_scores = results["best fixed"][:, column]
        if society == "responsive":
            cost = results["best for blind"][:, column] - blind_scores
            print(f"response to the policy best for blind: {cost.mean():+.3f}±{margin(cost):.3f}")


if __name__ == "__main__":
    main()
