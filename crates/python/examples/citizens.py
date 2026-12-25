"""Let the inhabitants of whole societies learn to respond to taxes, each for its own good.

Everyone walks by the built-in rule and trades by a shared strategy: a formula for how much to value
money and what to demand on a sale, given the tax rates and the share of life lived. In training,
every agent is born with its own random variation of the strategy. Its score is its lifetime utility
against that of its compatriots, so what helps one at the expense of others counts in full and
what helps society does not. The strategy then moves towards the variations that scored well: an
evolution strategy in which each life is a sample.
"""

from __future__ import annotations

import json
from typing import TYPE_CHECKING, Any

import numpy as np

from sugarscape import Worlds

if TYPE_CHECKING:
    from collections.abc import Mapping, Sequence

BLOCKS = ("own", "public")
# Columns of the observation.
EARNED, PRICES = 8, slice(9, 11)
LIVED, SALES, WEALTH, ESTATE, INCOME = 5, 11, 12, 13, 14
FEATURES = ("constant", "lived", "sales", "wealth", "estate", "income")
MARKUP_MAX = 2**20
IDENTITIES_MAX = 40_000


def features(seen: np.ndarray) -> np.ndarray:
    """Lay out what the strategy responds to.

    Income tax enters as the logarithm of what it multiplies a net price by. A seller who only
    wants its least acceptable price after tax would have a coefficient of 1 there.
    Wealth taxes are small, so they are counted in fifths to put them on the scale of the others.
    """
    income = -np.log1p(-np.minimum(seen[:, INCOME], 0.99))
    ones = np.ones(len(seen))
    wealth = 5 * seen[:, WEALTH]
    columns = [ones, seen[:, LIVED], seen[:, SALES], wealth, seen[:, ESTATE], income]
    return np.stack(columns, axis=1)


def terms(strategy: np.ndarray, seen: np.ndarray) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Turn a strategy, or one per row, into the arguments of `Worlds.step`.

    The first row of a strategy gives ln(thrift), the second ln(1 + markup).
    """
    logs = np.einsum("...tf,...f->...t", strategy, features(seen))
    thrifts = np.rint(np.exp(np.clip(logs[:, 0], 0, 5))).astype(np.int64)
    markups = np.rint(10_000 * np.expm1(np.clip(logs[:, 1], 0, 4.6))).astype(np.int64)
    return np.full(len(seen), -1), thrifts, np.minimum(markups, MARKUP_MAX)


class Citizens:
    """A society in which everyone trades by one strategy."""

    def __init__(self, strategy: np.ndarray, *, blind: bool = False) -> None:
        """Keep the strategy. The `blind` believe that there are no taxes."""
        self.strategy, self.blind = strategy, blind

    def __call__(self, seen: np.ndarray, _: np.ndarray) -> tuple[np.ndarray, ...]:
        """Decide for every living agent at once."""
        if self.blind:
            seen = seen.copy()
            seen[:, [SALES, WEALTH, ESTATE, INCOME]] = 0.0
        return terms(self.strategy, seen)


def learn(
    config: Mapping[str, Any],
    choices: Mapping[str, Sequence[Any]],
    *,
    generations: int = 150,
    worlds: int = 32,
    ticks: int = 300,
    spread: float = 0.25,
    rate: float = 0.05,
    seed: int = 0,
) -> np.ndarray:
    """Return the strategy after some generations, each a set of worlds with different taxes."""
    random = np.random.default_rng(seed)
    # Begin with the built-in rule.
    strategy = np.zeros((2, len(FEATURES)))
    strategy[0, 0] = np.log(config["market"].get("thrift", 4))
    momentum, scale = np.zeros_like(strategy), np.zeros_like(strategy)
    longest = config["lifespan"][1]
    batch = Worlds(config, [0] * worlds, blocks=BLOCKS, workers=4)
    base = batch.policy(0)
    trail = []
    for generation in range(1, generations + 1):
        for world in range(worlds):
            batch.reset(world, int(random.integers(2**62)))
            taxes = {
                field: values[random.integers(len(values))] for field, values in choices.items()
            }
            batch.enact(world, json.dumps(base | taxes))
        variations = random.standard_normal((worlds, IDENTITIES_MAX, *strategy.shape), np.float32)
        utility = np.zeros((worlds, IDENTITIES_MAX))
        counted = np.zeros(worlds, dtype=np.int64)
        for tick in range(ticks):
            seen, _ = batch.observe()
            identities = batch.identities()
            home = np.repeat(np.arange(worlds), np.diff(batch.offsets()))
            if tick == ticks - longest:
                # Everyone born so far will complete its life in time.
                np.maximum.at(counted, home, identities + 1)
            own = strategy + spread * variations[home, identities]
            rewards, _ = batch.step(*terms(own, seen))
            utility[home, identities] += rewards
        slope, lives = np.zeros_like(strategy), 0
        for world, count in enumerate(counted):
            if count:
                scores = utility[world, :count]
                scores = (scores - scores.mean()) / max(scores.std(), 1e-9)
                slope += np.tensordot(scores, variations[world, :count], axes=1)
                lives += count
        slope /= max(lives, 1)
        # Adam, uphill.
        momentum = 0.9 * momentum + 0.1 * slope
        scale = 0.99 * scale + 0.01 * slope**2
        corrected = np.sqrt(scale / (1 - 0.99**generation)) + 1e-9
        strategy = strategy + rate * momentum / (1 - 0.9**generation) / corrected
        trail.append(strategy)
    # The mean of the last third is steadier than the last step.
    return np.mean(trail[-max(1, generations // 3) :], axis=0)
