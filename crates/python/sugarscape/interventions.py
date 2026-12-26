"""Changes that a running economy can take, from the coming tick on.

Each one changes a setting that nothing in the state was derived from, or destroys a stock that is
then accounted for. Everything else, such as the map, traits, or which institutions exist, shaped
the world from its founding and needs a new one: `experiment` without a `branch` compares such
worlds. Rates and shares are in basis points: 10,000 is one hundred percent.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import TYPE_CHECKING, Any, Unpack

if TYPE_CHECKING:
    from sugarscape.settings import Government


class Intervention:
    """A change to a running economy."""

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the engine's form of the change in a world with these settings."""
        raise NotImplementedError


@dataclass(frozen=True, init=False)
class Policy(Intervention):
    """Change rates and transfers of the government; what is not given stays.

    The period, the mint, and the vote bind the government and cannot change.
    """

    changes: dict[str, Any] = field(default_factory=dict)

    def __init__(self, **changes: Unpack[Government]) -> None:
        """Name the settings of the government that change."""
        object.__setattr__(self, "changes", dict(changes))

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the whole new policy."""
        policy = world.get("government")
        if policy is None:
            message = "there is no government; found the economy with government={}"
            raise ValueError(message)
        return {"policy": {**policy, **self.changes}}


@dataclass(frozen=True)
class Inheritance(Intervention):
    """Let living children inherit estates, or destroy every estate."""

    allowed: bool

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the engine's form."""
        return {"inheritance": self.allowed}


@dataclass(frozen=True)
class Regrowth(Intervention):
    """Units of each good that regrow per cell and tick, up to the cell's capacity."""

    units: int

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the engine's form."""
        return {"regrowth": self.units}


@dataclass(frozen=True)
class Trade(Intervention):
    """Most barter deals a pair of neighbors makes per tick. Zero forbids barter."""

    deals: int

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the engine's form."""
        return {"trade": self.deals}


@dataclass(frozen=True)
class Productivity(Intervention):
    """Output of firms per tick of one worker with one unit of capital."""

    value: int

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the engine's form."""
        return {"productivity": self.value}


@dataclass(frozen=True)
class Automation(Intervention):
    """Work a unit of capital does by itself, as a share of a worker's, from `arrival` on."""

    share: int

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the engine's form."""
        return {"automation": self.share}


@dataclass(frozen=True)
class Entry(Intervention):
    """Most firms per good that open in a tick, where owners can open and close them."""

    entrants: int

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the engine's form."""
        return {"entry": self.entrants}


@dataclass(frozen=True)
class Lending(Intervention):
    """Rules of the bank, which keeps its reserve. What is not given stays.

    Debt above a lowered leverage stays, and the bank lends nothing until it is repaid.
    """

    leverage: int | None = None
    interest: int | None = None
    collateral: int | None = None

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the bank's whole new terms."""
        credit = world.get("credit")
        if credit is None:
            message = "there is no bank; found the economy with credit={}"
            raise ValueError(message)
        terms = {
            "leverage": self.leverage,
            "interest": self.interest,
            "collateral": self.collateral,
        }
        return {
            "lending": {
                key: credit[key] if value is None else value for key, value in terms.items()
            }
        }


@dataclass(frozen=True)
class DestroyCapital(Intervention):
    """Destroy this share of every firm's capital, rounded down; each firm keeps one unit."""

    share: int

    def native(self, world: dict[str, Any]) -> dict[str, Any]:
        """Return the engine's form."""
        return {"destruction": self.share}
