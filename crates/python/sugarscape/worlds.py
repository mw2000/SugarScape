"""Batches of worlds, and the actions their inhabitants choose from."""

from __future__ import annotations

import json
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

import numpy as np

from sugarscape import _native

if TYPE_CHECKING:
    from collections.abc import Mapping, Sequence

    from numpy.typing import NDArray


class Worlds(_native.Batch):
    """Worlds with the same rules and different seeds, played together.

    `config` holds the keys of `[world]` in an experiment file. Methods come from `_native.Batch`;
    arrays have one row per acting agent, in order of world and then identity.
    """

    def __new__(
        cls,
        config: Mapping[str, Any],
        seeds: Sequence[int],
        *,
        reach: int | None = None,
        blocks: Sequence[str] = ("own", "sight", "public"),
        reward: str = "utility",
        focus: int | None = None,
        workers: int = 1,
    ) -> Worlds:
        """Found one world per seed. With a `focus`, only that identity acts and observes."""
        options = {
            "seeds": [int(seed) for seed in seeds],
            "reach": reach,
            "blocks": list(blocks),
            "reward": reward,
            "focus": focus,
            "workers": workers,
        }
        return super().__new__(cls, json.dumps(dict(config)), json.dumps(options))

    def policy(self, world: int) -> dict[str, Any]:
        """Return the government's policy now in force."""
        return json.loads(self.config(world))["government"]


@dataclass(frozen=True)
class Actions:
    """Numbers one agent's possible decisions: `path + paths * (thrift + thrifts * markup)`.

    `thrifts` lists the weights of money to choose from; 0 is the market's own. `markups` lists what
    to demand on sales beyond the least acceptable price, in basis points of it. Without `moves`,
    agents walk by the built-in rule and choose only their terms of trade.
    """

    paths: int
    thrifts: tuple[int, ...] = (0,)
    markups: tuple[int, ...] = (0,)
    moves: bool = True

    @property
    def count(self) -> int:
        """Number of decisions."""
        return (self.paths if self.moves else 1) * len(self.thrifts) * len(self.markups)

    def decode(self, actions: NDArray[np.integer]) -> tuple[NDArray[np.int64], ...]:
        """Split decisions into the paths, thrifts, and markups that `Worlds.step` takes."""
        actions = np.asarray(actions, dtype=np.int64)
        if actions.size and not (actions.min() >= 0 and actions.max() < self.count):
            message = f"actions must be in 0..{self.count}"
            raise ValueError(message)
        paths = np.full_like(actions, -1)
        if self.moves:
            actions, paths = np.divmod(actions, self.paths)
        markups, thrifts = np.divmod(actions, len(self.thrifts))
        return paths, np.array(self.thrifts)[thrifts], np.array(self.markups)[markups]

    def mask(self, paths: NDArray[np.bool_]) -> NDArray[np.int8]:
        """Mark the decisions whose path is open."""
        if not self.moves:
            return np.ones((len(paths), self.count), dtype=np.int8)
        return np.tile(paths, (1, self.count // self.paths)).astype(np.int8)
