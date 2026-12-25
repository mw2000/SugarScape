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
    """Numbers one agent's possible decisions: `path + paths * thrift level`.

    `thrifts` lists the weights of money to choose from; 0 is the market's own. Without `moves`,
    agents walk by the built-in rule and choose only a thrift.
    """

    paths: int
    thrifts: tuple[int, ...] = (0,)
    moves: bool = True

    @property
    def count(self) -> int:
        """Number of decisions."""
        return (self.paths if self.moves else 1) * len(self.thrifts)

    def decode(self, actions: NDArray[np.integer]) -> tuple[NDArray[np.int64], NDArray[np.int64]]:
        """Split decisions into the paths and thrifts that `Worlds.step` takes."""
        actions = np.asarray(actions, dtype=np.int64)
        if actions.size and not (actions.min() >= 0 and actions.max() < self.count):
            message = f"actions must be in 0..{self.count}"
            raise ValueError(message)
        thrifts = np.asarray(self.thrifts, dtype=np.int64)
        if not self.moves:
            return np.full_like(actions, -1), thrifts[actions]
        return actions % self.paths, thrifts[actions // self.paths]

    def mask(self, paths: NDArray[np.bool_]) -> NDArray[np.int8]:
        """Mark the decisions whose path is open."""
        if not self.moves:
            return np.ones((len(paths), self.count), dtype=np.int8)
        return np.tile(paths, (1, len(self.thrifts))).astype(np.int8)
