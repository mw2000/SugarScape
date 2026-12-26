"""Published models with known answers, to learn from and to test methods on."""

from __future__ import annotations

import json
import math
from typing import TYPE_CHECKING, Literal, Self

import numpy as np

from sugarscape import _native

if TYPE_CHECKING:
    from collections.abc import Sequence

    from numpy.typing import NDArray


class Exchange:
    """People who meet in random pairs and only exchange money.

    Without a `stake`, two people pool their money and divide it at random (Drăgulescu and
    Yakovenko, 2000). With one, they bet that share of the poorer one's money on a fair coin, the
    Yard-Sale model (Chakraborti, 2002). `tax` collects a share of everyone's money each tick and
    pays it back in equal parts. Both are fractions, kept to 0.0001 and 0.000001.

    >>> gini(Exchange(people=10_000, money=1_000, seed=1).run(1_000).money)  # close to 1/2
    """

    def __init__(
        self,
        *,
        people: int,
        money: int,
        stake: float | None = None,
        tax: float = 0.0,
        seed: int = 0,
    ) -> None:
        """Give `people` the same whole number of units of `money`."""
        rule = "pool" if stake is None else {"stake": _units(stake, 10_000, "stake")}
        market = {"people": people, "money": money, "rule": rule}
        market["tax"] = _units(tax, 1_000_000, "tax")
        self._native = _native.Exchange(json.dumps(market), seed)

    def run(self, ticks: int) -> Self:
        """Let everyone meet somebody in each of some ticks, and return the market itself."""
        self._native.advance(ticks)
        return self

    @property
    def money(self) -> NDArray[np.uint64]:
        """Money by person."""
        return self._native.money

    @property
    def pot(self) -> int:
        """Collected money that did not divide evenly and waits to be paid out."""
        return self._native.pot

    @property
    def tick(self) -> int:
        """Completed ticks."""
        return self._native.tick


class Segregation:
    """Schelling's checkerboard (1971): people of two colors move if too few neighbors are alike.

    `demand` is the least share of one's neighbors, among up to eight, that must have one's own
    color, or the least number among 1, 2, ... 8 neighbors. `move` is "nearest", to the closest
    empty cell where one would be content, or "random", to any empty cell.

    >>> Segregation(rows=13, columns=16, people=138, demand=1 / 2, seed=1).run().like
    """

    def __init__(
        self,
        *,
        rows: int,
        columns: int,
        people: int,
        demand: float | Sequence[int],
        move: Literal["nearest", "random"] = "nearest",
        seed: int = 0,
    ) -> None:
        """Place `people`, half of each color, at random."""
        if isinstance(demand, int | float):
            # A third of three neighbors is one, whatever the rounding of 1 / 3.
            least = [math.ceil(round(demand * all_, 9)) for all_ in range(1, 9)]
        else:
            least = list(demand)
        board = {"rows": rows, "columns": columns, "people": people, "demand": least, "move": move}
        self._native = _native.Segregation(json.dumps(board), seed)

    def run(self, ticks: int = 1_000) -> Self:
        """Give everybody up to so many turns, until nobody moves, and return the board itself."""
        for _ in range(ticks):
            if self._native.step() == 0:
                break
        return self

    @property
    def cells(self) -> NDArray[np.uint8]:
        """Color of whoever lives on each cell, by row and column. Zero is empty."""
        return self._native.cells

    @property
    def neighbors(self) -> NDArray[np.uint32]:
        """Neighbors of the same and of the other color, one row per person."""
        return self._native.neighbors

    @property
    def like(self) -> float:
        """Share of all neighbors that have the same color."""
        same, other = self.neighbors.sum(axis=0)
        return float(same / (same + other)) if same + other else math.nan

    @property
    def tick(self) -> int:
        """Completed ticks."""
        return self._native.tick


class Sugarscape:
    """The sugarscape of Epstein and Axtell's Growing Artificial Societies (1996), Chapter II.

    Every tick sugar grows back by `growback` on each cell of the book's 50 by 50 torus, up to its
    capacity. Then everybody moves once, one after another in a new random order, to the nearest
    of the free cells with the most sugar that they see along their row and column, collects it
    all, burns their metabolism, and dies when nothing is left. With a `lifespan` people also die
    of age, and each of the dead is replaced at once by a newcomer on a random free cell. Every
    trait is drawn uniformly from its inclusive range, in whole units.

    The defaults are the book's study of wealth, rules ({G1}, {M, R[60,100]}). Without a lifespan
    and with 400 people it is the study of carrying capacity, rules ({G1}, {M}).

    >>> gini(Sugarscape(seed=1).run(1_000).wealth)  # the book reports 0.503 for its run
    """

    def __init__(
        self,
        *,
        people: int = 250,
        vision: tuple[int, int] = (1, 6),
        metabolism: tuple[int, int] = (1, 4),
        endowment: tuple[int, int] = (5, 25),
        lifespan: tuple[int, int] | None = (60, 100),
        growback: int = 1,
        seed: int = 0,
    ) -> None:
        """Fill the land, and place `people` on distinct random cells."""
        colony = {
            "people": people,
            "vision": list(vision),
            "metabolism": list(metabolism),
            "endowment": list(endowment),
            "lifespan": None if lifespan is None else list(lifespan),
            "growback": growback,
        }
        self._native = _native.Sugarscape(json.dumps(colony), seed)

    def run(self, ticks: int) -> Self:
        """Advance some ticks, and return the sugarscape itself."""
        self._native.advance(ticks)
        return self

    @property
    def wealth(self) -> NDArray[np.uint64]:
        """Sugar held by each of the living."""
        return self._native.wealth

    @property
    def places(self) -> NDArray[np.uint32]:
        """Row from the north and column of each of the living."""
        cells = self._native.foragers[:, 0]
        return np.stack(np.divmod(cells, _native.Sugarscape.capacity().shape[1]), axis=1)

    @property
    def vision(self) -> NDArray[np.uint32]:
        """Cells that each of the living sees in each of the four directions."""
        return self._native.foragers[:, 1]

    @property
    def metabolism(self) -> NDArray[np.uint32]:
        """Sugar that each of the living burns in a move."""
        return self._native.foragers[:, 2]

    @property
    def age(self) -> NDArray[np.uint32]:
        """Moves that each of the living has made."""
        return self._native.foragers[:, 3]

    @property
    def lifespan(self) -> NDArray[np.uint32]:
        """Moves that each of the living will make if not starved first, or 0 without a limit."""
        return self._native.foragers[:, 4]

    @property
    def turns(self) -> NDArray[np.uint32]:
        """Moves of the last tick in their order.

        Columns: the mover's row in the arrays before the tick, its cell before and after, counted
        by rows from the north, its harvest, and its fate: 0 lives, 1 starves, 2 dies of age.
        """
        return self._native.turns

    @property
    def land(self) -> NDArray[np.uint8]:
        """Sugar on each cell, by row from the north and column."""
        return self._native.land

    @property
    def capacity(self) -> NDArray[np.uint8]:
        """Capacity of each cell, by row from the north and column, close to the book's map."""
        return _native.Sugarscape.capacity()

    @property
    def tick(self) -> int:
        """Completed ticks."""
        return self._native.tick


def gini(values: NDArray[np.integer] | Sequence[int]) -> float:
    """Return the Gini coefficient of whole numbers: 0 if all are equal, near 1 if one has all."""
    return _native.gini(np.asarray(values, dtype=np.uint64))


def _units(share: float, whole: int, name: str) -> int:
    """Count a fraction in units of the engine, and refuse one that they cannot express."""
    units = round(share * whole)
    if share < 0 or (share > 0 and units == 0):
        message = f"{name} must be a fraction of at least {1 / whole:g}"
        raise ValueError(message)
    return units
