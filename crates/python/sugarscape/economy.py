"""One economy to run, look into, and branch."""

from __future__ import annotations

import json
from typing import TYPE_CHECKING, Any, Unpack

import pandas as pd

from sugarscape import _native
from sugarscape.interventions import Intervention, Policy

if TYPE_CHECKING:
    from collections.abc import Sequence

    import numpy as np
    from numpy.typing import NDArray

    from sugarscape.settings import Government, World


class Economy:
    """An artificial economy.

    The same settings and seed always give the same history, on any number of threads.

    >>> economy = Economy(seed=42, agents=400, vision=[1, 6]).run(100)
    >>> economy.history()[["tick", "population", "gini"]].tail()
    """

    def __init__(self, *, seed: int = 0, **world: Unpack[World]) -> None:
        """Found an economy. `World` describes the settings."""
        self._native = _native.Economy(json.dumps({**world, "seed": seed}))

    @classmethod
    def _wrap(cls, native: _native.Economy) -> Economy:
        economy = cls.__new__(cls)
        economy._native = native
        return economy

    def run(self, ticks: int, *, shock: int = 0, every: int = 1, threads: int = 1) -> Economy:
        """Advance some ticks, and return the economy itself.

        `shock` destroys up to so many units of each good on every cell at the start of the first
        tick. Observes every so many ticks and always the last; observing takes time in a large
        world. `threads` share the work of one world, which pays from about 100,000 agents.
        """
        self._native.advance(ticks, shock, every, threads)
        return self

    def fork(self) -> Economy:
        """Return an independent copy with the same past.

        Copies that are treated alike stay alike. Any difference between copies is the effect of
        what was done to them, in this one world; `experiment` with a `branch` repeats that over
        many worlds and tells how sure it is.
        """
        return self._wrap(self._native.copy())

    def enact(self, **changes: Unpack[Government]) -> Economy:
        """Change the government's policy from the coming tick on, and return the economy itself.

        What is not mentioned stays. The period, the mint, and the vote bind the government. The
        same as `intervene(Policy(...))`.
        """
        return self.intervene(Policy(**changes))

    def intervene(self, *changes: Intervention) -> Economy:
        """Change the running economy from the coming tick on, and return the economy itself.

        `sugarscape.interventions` lists what may change. A change the economy cannot take is
        refused with the reason, and leaves it as it was; changes before it stay.

        >>> reform = economy.fork().intervene(Productivity(20_000), DestroyCapital(5_000))
        """
        for change in changes:
            self._native.intervene(json.dumps(change.native(self.world)))
        return self

    def replay(self) -> Economy:
        """Found the economy again and repeat every shock and intervention up to now.

        The copy has no history. Its `fingerprint` equals this one's unless something outside the
        recorded course changed the world, which nothing in this package can do. Forks of forks
        replay the same way. A restored economy does not know its past and refuses.
        """
        return self._wrap(self._native.replay())

    @property
    def course(self) -> dict[str, list[dict[str, Any]]] | None:
        """Every shock and intervention since the founding, by the ticks completed before it.

        None for an economy restored from a snapshot.
        """
        course = self._native.course()
        return None if course is None else json.loads(course)

    def history(self, metrics: Sequence[str] | None = None) -> pd.DataFrame:
        """Return what was observed so far, one row per observed tick.

        `METRICS` lists the names, and the metrics crate's README their formulas. Without a choice
        gives those that this world gives a meaning, `metrics`: no prices without a market, no birth
        rate without births. A statistic that does not exist is missing, such as a price when
        nothing was sold.
        """
        names = ["tick", *(name for name in metrics if name != "tick")] if metrics else None
        return pd.DataFrame(self._native.observations(names or self.metrics))

    @property
    def metrics(self) -> list[str]:
        """Names of the metrics that this world gives a meaning, a part of `METRICS`."""
        return self._native.meaningful()

    def agents(self) -> pd.DataFrame:
        """Return the living, one row per person by identity. Founders have the parents -1."""
        return pd.DataFrame(self._native.people()).set_index("id")

    def firms(self) -> pd.DataFrame:
        """Return the open firms, one row per firm by number."""
        return pd.DataFrame(self._native.companies()).set_index("id")

    @property
    def land(self) -> NDArray[np.uint32]:
        """Units on every cell now: by good, row, and column."""
        return self._native.land

    @property
    def capacity(self) -> NDArray[np.uint32]:
        """Most units every cell can hold: by good, row, and column."""
        return self._native.capacity

    @property
    def tick(self) -> int:
        """Completed ticks."""
        return self._native.tick

    @property
    def population(self) -> int:
        """Number of the living."""
        return self._native.population

    @property
    def treasury(self) -> int:
        """Money the government holds."""
        return self._native.treasury

    @property
    def bank(self) -> dict[str, int]:
        """The bank's own money, and losses it has yet to cover."""
        vault, deficit = self._native.bank
        return {"vault": vault, "deficit": deficit}

    @property
    def world(self) -> dict[str, Any]:
        """All settings, with the policy now in force. Leaves out what the world does not have."""
        settings = json.loads(self._native.describe())
        return {key: value for key, value in settings.items() if value is not None}

    @property
    def fingerprint(self) -> str:
        """Hash of the state. Equal states, and only those, share it."""
        return self._native.fingerprint

    def snapshot(self) -> bytes:
        """Return the state as the bytes that the command line writes, without the history."""
        return self._native.snapshot()

    @classmethod
    def restore(cls, snapshot: bytes) -> Economy:
        """Continue from a snapshot, with an empty history."""
        return cls._wrap(_native.Economy.restore(snapshot))

    def __repr__(self) -> str:
        """Say how far the economy has come."""
        seed = self.world["seed"]
        return f"<Economy seed={seed} tick={self.tick} population={self.population:,}>"
