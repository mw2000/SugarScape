"""Why does the 95% set leave out the truth too often? Test draws from large pools of worlds.

    python calibration/tails.py calibration/recovery.toml --draw 20261231 --cases 12 --seed 1000001

Draws truths as coverage.py does and runs 2,000 worlds of each, on seeds from `seed + 10000 i`. Then
it draws a candidate's worlds and 32 worlds of data from the same pool, 4,000 times, so that the
candidate did make the data, and counts how often the test at 5% rejects it. `normal` replaces the
worlds with normal draws of the same means and covariance; the columns after it use the worlds, by
their number per candidate. `kurtosis` is the largest of any target's, 3 for a normal distribution.
Takes about eight minutes on four threads.
"""

from __future__ import annotations

import argparse
import random
import sys
import tomllib
from pathlib import Path

import numpy as np
import pandas as pd
from coverage import TRUTHS, assign, f_quantile, moments

POOL, PART, DATA, DRAWS = 2000, 500, 32, 4000


def rejected(
    pool: np.ndarray, worlds: int, generator: np.random.Generator, *, normal: bool = False
) -> float:
    """Share of draws in which Hotelling's test at 5% rejects worlds that made the data."""
    size = pool.shape[1]
    freedom = worlds - size
    critical = (worlds - 1) * size / freedom * f_quantile(0.95, size, freedom)
    mean, root = pool.mean(axis=0), np.linalg.cholesky(np.cov(pool.T))
    count = 0
    for _ in range(DRAWS):
        if normal:
            drawn = mean + generator.standard_normal((worlds + DATA, size)) @ root.T
        else:
            drawn = pool[generator.choice(len(pool), worlds + DATA, replace=False)]
        model, data = drawn[:worlds], drawn[worlds:]
        gap = model.mean(axis=0) - data.mean(axis=0)
        form = gap @ np.linalg.solve(np.cov(model.T), gap)
        count += form / (1 / worlds + 1 / DATA) > critical
    return count / DRAWS


def main() -> None:
    """Print a row per truth, then the means."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("file", type=Path)
    parser.add_argument("--draw", type=int, required=True, help="seed of the drawn truths")
    parser.add_argument("--cases", type=int, required=True)
    parser.add_argument("--seed", type=int, required=True, help="first seed of case 0")
    arguments = parser.parse_args()
    file = tomllib.loads(arguments.file.read_text())
    draw, generator = random.Random(arguments.draw), np.random.default_rng(1)
    rows = []
    for case in range(arguments.cases):
        world = {k: list(v) if isinstance(v, list) else v for k, v in file["world"].items()}
        values = {}
        for part in TRUTHS.split(","):
            setting, bounds = part.split("=")
            values[setting] = draw.randint(*map(int, bounds.split(":")))
            assign(world, setting, values[setting])
        first = arguments.seed + 10_000 * case
        starts = range(first, first + POOL, PART)
        pool = pd.concat([moments(file, world, start, PART) for start in starts]).to_numpy()
        scores = (pool - pool.mean(axis=0)) / pool.std(axis=0)
        row = {**values, "kurtosis": (scores**4).mean(axis=0).max()}
        row["normal"] = rejected(pool, 16, generator, normal=True)
        row |= {str(worlds): rejected(pool, worlds, generator) for worlds in (16, 32, 64, 128)}
        rows.append(row)
        sys.stdout.write(pd.DataFrame([row]).to_string(index=False, header=case == 0) + "\n")
        sys.stdout.flush()
    table = pd.DataFrame(rows)[["normal", "16", "32", "64", "128"]]
    sys.stdout.write(f"\nMean share rejected\n{table.mean().round(3).to_string()}\n")


if __name__ == "__main__":
    main()
