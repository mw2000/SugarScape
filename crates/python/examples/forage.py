"""Train one forager with masked PPO, and compare it with the built-in rule on unseen worlds."""

from __future__ import annotations

import argparse

import numpy as np
from sb3_contrib import MaskablePPO
from stable_baselines3.common.env_util import make_vec_env
from stable_baselines3.common.vec_env import VecNormalize

from sugarscape import ForagerEnv, Worlds

WORLD = {"width": 30, "height": 30, "agents": 144, "spice": [1, 4], "ties": "index"}
TICKS = 200
EVALUATION = range(2_000_000, 2_000_400)
STUDENT_T = 1.966  # 95%, 399 degrees of freedom


def play(decide: object) -> np.ndarray:
    """Return lifetime utility within `TICKS`, one value per evaluation seed."""
    worlds = Worlds(WORLD, EVALUATION, focus=0, workers=4)
    total = np.zeros(len(EVALUATION))
    for _ in range(TICKS):
        rows = np.diff(worlds.offsets()).astype(bool)
        rewards, _ = worlds.step(decide(*worlds.observe()))
        total[rows] += rewards
    return total


def main() -> None:
    """Train, then print every policy's mean and its paired difference from the rule."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--steps", type=int, default=1_600_000)
    parser.add_argument("--seed", type=int, default=1)
    arguments = parser.parse_args()

    env = make_vec_env(lambda: ForagerEnv(WORLD, ticks=TICKS), n_envs=32, seed=arguments.seed)
    env = VecNormalize(env)
    model = MaskablePPO(
        "MlpPolicy",
        env,
        n_steps=256,
        batch_size=1024,
        ent_coef=0.005,
        policy_kwargs={"net_arch": [128, 128]},
        seed=arguments.seed,
        device="cpu",
    )
    model.learn(arguments.steps)

    def learned(seen: np.ndarray, paths: np.ndarray) -> np.ndarray:
        if len(seen) == 0:
            return np.zeros(0, dtype=np.int64)
        return model.predict(env.normalize_obs(seen), action_masks=paths, deterministic=True)[0]

    random = np.random.default_rng(arguments.seed)
    policies = {
        "rule": lambda seen, _: np.full(len(seen), -1),
        "stay": lambda seen, _: np.zeros(len(seen), dtype=np.int64),
        "random": lambda _, paths: np.where(paths, random.random(paths.shape), -1).argmax(axis=1),
        "ppo": learned,
    }
    rule = play(policies["rule"])
    for name, decide in policies.items():
        total = play(decide)
        difference = total - rule
        margin = STUDENT_T * difference.std(ddof=1) / len(difference) ** 0.5
        print(f"{name:8}{total.mean():9.2f}{difference.mean():+9.2f} ± {margin:.2f}")


if __name__ == "__main__":
    main()
