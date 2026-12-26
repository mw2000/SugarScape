"""Experiments over many worlds, and what they allow to conclude."""

from __future__ import annotations

import itertools
import json
import os
import re
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

import numpy as np
import pandas as pd

from sugarscape import _native

if TYPE_CHECKING:
    from collections.abc import Mapping, Sequence
    from pathlib import Path

    from matplotlib.axes import Axes
    from numpy.typing import NDArray

    from sugarscape.settings import World

# Distinguishable with every common form of color blindness (Okabe and Ito).
COLORS = ("#0072B2", "#D55E00", "#009E73", "#CC79A7", "#E69F00", "#56B4E9", "#000000")


@dataclass(frozen=True)
class Results:
    """Observations of every arm on every seed.

    `data` has one row per arm, seed, and observed tick. `parameters` has the settings that each arm
    changed. The first arm is the control. A world is one independent observation: people in it and
    ticks of it are not, so every interval here is over worlds.
    """

    data: pd.DataFrame
    parameters: pd.DataFrame

    @property
    def arms(self) -> list[str]:
        """Names of the arms, control first."""
        return list(self.parameters.index)

    def worlds(self, metric: str, *, tick: int | None = None, window: int = 1) -> pd.DataFrame:
        """Return one value per world: a row per seed and a column per arm.

        Without a `tick` takes the last. A longer `window` first averages every world over its
        observations in the `window` ticks up to then. Missing if any of those is missing.
        """
        ticks = self.data["tick"]
        end = ticks.max() if tick is None else tick
        rows = self.data.loc[(ticks > end - window) & (ticks <= end)]
        if rows.empty:
            message = f"nothing was observed in the {window} ticks up to {end}"
            raise ValueError(message)
        groups = rows.groupby(["seed", "arm"], observed=True)[metric]
        values = groups.agg(lambda values: values.mean(skipna=False))
        return values.unstack("arm").loc[:, self.arms]

    def summary(
        self, metrics: Sequence[str] | None = None, *, tick: int | None = None, window: int = 1
    ) -> pd.DataFrame:
        """Estimate every arm, and its difference from the control on the same seeds.

        `margin` is half the width of a 95% Student t interval over `worlds`, those that have the
        statistic. `difference` compares seed by seed, over `pairs` in which both worlds have it, so
        it describes joint survivors where worlds die out. `p` tests a zero difference, and
        `p_holm` adjusts it by Holm's method for every difference in the table, so that the chance
        of any false finding among them stays below the level it is compared to. The intervals are
        not adjusted.
        """
        rows = []
        for metric in metrics or [
            name for name in self.data if name not in ("arm", "seed", "tick")
        ]:
            values = self.worlds(metric, tick=tick, window=window)
            for arm in self.arms:
                own = values[arm].to_numpy(dtype=np.float64)
                control = values[self.arms[0]].to_numpy(dtype=np.float64)
                row = {"metric": metric, "arm": arm, "worlds": int((~np.isnan(own)).sum())}
                row["mean"], row["margin"] = _estimate(own)
                if arm != self.arms[0]:
                    differences = own - control
                    row["difference"], row["difference_margin"] = _estimate(differences)
                    row["p"] = _test(differences)
                    row["pairs"] = int((~np.isnan(differences)).sum())
                rows.append(row)
        table = pd.DataFrame(rows).set_index(["metric", "arm"])
        if "pairs" in table:
            table["pairs"] = table["pairs"].astype("Int64")
            tested = table["p"].notna()
            table["p_holm"] = np.nan
            table.loc[tested, "p_holm"] = _native.holm(table.loc[tested, "p"].to_numpy(np.float64))
        return table

    def plot(self, metric: str, *, difference: bool = False, ax: Axes | None = None) -> Axes:
        """Draw the mean of every arm over time with its 95% interval over worlds.

        With `difference` draws the paired difference from the control. Needs matplotlib.
        """
        from matplotlib import pyplot as plt  # noqa: PLC0415 - optional

        if ax is None:
            _, ax = plt.subplots(figsize=(6, 3.7), layout="constrained")
        tables = {
            arm: rows.pivot_table(index="tick", columns="seed", values=metric, dropna=False)
            for arm, rows in self.data.groupby("arm", observed=True)
        }
        for index, arm in enumerate(self.arms):
            values = tables[arm]
            if difference and index == 0:
                continue
            if difference:
                values = values - tables[self.arms[0]]
            means, margins = np.array([_estimate(row) for row in values.to_numpy(np.float64)]).T
            color = COLORS[index % len(COLORS)]
            ax.plot(values.index, means, color=color, label=arm)
            ax.fill_between(
                values.index, means - margins, means + margins, color=color, alpha=0.2, lw=0
            )
        label = metric.replace("_", " ")
        if difference:
            ax.axhline(0, color="0.4", lw=0.8)
            label = f"{label}, difference from {self.arms[0]}"
        ax.set(xlabel="tick", ylabel=label)
        ax.spines[["top", "right"]].set_visible(False)
        ax.legend(frameon=False)
        return ax

    def to_parquet(self, path: str | Path) -> None:
        """Write all observations with the changed settings of their arm. Needs pyarrow."""
        self.data.merge(self.parameters.astype(str), left_on="arm", right_index=True).to_parquet(
            path, index=False
        )


def experiment(
    world: World | None = None,
    *,
    ticks: int,
    replications: int,
    arms: Mapping[str, Mapping[str, Any]] | None = None,
    parameters: Mapping[str, Sequence[Any]] | None = None,
    branch: int = 0,
    shocks: Mapping[str, Mapping[int, int]] | None = None,
    interventions: Mapping[str, Mapping[int, Mapping[str, Any]]] | None = None,
    seed: int = 1,
    metrics: Sequence[str] | None = None,
    every: int = 1,
    workers: int | None = None,
) -> Results:
    """Run several versions of a world on the same consecutive seeds.

    Give either `arms`, a name and the changed settings of each, or `parameters`, lists of values to
    combine in every way after an unchanged "base". The first arm is the control. A name with a dot
    reaches into an institution: `"government.sales_tax"` keeps the government's other settings.

    Arms with the same seed share all random draws that both of them make, which usually narrows the
    interval of their difference. With a `branch`, they also share one past up to that tick, and
    then the settings in which an arm differs come into force: rates and transfers of the
    government, inheritance, regrowth, trade, `industry.productivity`, `industry.automation`,
    `industry.entrants`, and the `credit` terms other than the reserve. Any other difference is
    refused with its name.

    `shocks` gives, for an arm, the units destroyed on every cell by tick. `interventions` gives,
    for an arm, the settings that change by tick, by the same names, and `"destroy_capital"`, the
    share of every firm's capital destroyed in basis points. Arms that agree on every change up to
    a tick share their past up to it, so an arm whose changes extend another's branches off it.

    Observes every so many ticks and always the last. Without a choice of `metrics` observes those
    that some arm gives a meaning. Choose `metrics` and `every` to save memory in a large study. The
    number of `workers` does not affect results.

    >>> results = experiment(
    ...     {"agents": 400}, parameters={"vision": [[1, 1], [1, 10]]}, ticks=100, replications=20
    ... )
    >>> results.summary(["gini", "population"])
    """
    if (arms is None) == (parameters is None):
        message = "give either arms or parameters"
        raise ValueError(message)
    changes = dict(arms) if arms is not None else _combinations(parameters or {})
    if not changes:
        message = "an experiment needs at least one arm"
        raise ValueError(message)
    if unknown := (set(shocks or {}) | set(interventions or {})) - set(changes):
        message = f"shocks or interventions for unknown arms: {sorted(unknown)}"
        raise ValueError(message)
    design = {
        "version": 1,
        "name": "python",
        "ticks": ticks,
        "seed": seed,
        "replications": replications,
        "branch": branch,
        "world": dict(world or {}),
        "arms": [
            {
                "name": name,
                "world": dict(change),
                "shocks": [
                    {"tick": tick, "amount": amount}
                    for tick, amount in sorted((shocks or {}).get(name, {}).items())
                ],
                "interventions": [
                    _change(tick, change)
                    for tick, change in sorted((interventions or {}).get(name, {}).items())
                ],
            }
            for name, change in changes.items()
        ],
    }
    names = list(metrics or _native.meaningful(json.dumps(design)))
    columns = ["tick", *(name for name in names if name != "tick")]
    jobs = workers if workers is not None else os.cpu_count() or 1
    arm_names, table = _native.sample(json.dumps(design), columns, every, jobs)
    arm = pd.Categorical.from_codes(table.pop("arm"), arm_names)
    data = pd.DataFrame({"arm": arm, **table})
    settings = pd.DataFrame(
        [{key: _plain(value) for key, value in change.items()} for change in changes.values()],
        index=pd.Index(changes, name="arm"),
    )
    return Results(data, settings)


def _change(tick: int, change: Mapping[str, Any]) -> dict[str, Any]:
    """Write one tick's changes as an experiment file does."""
    world = {key: value for key, value in change.items() if key != "destroy_capital"}
    written: dict[str, Any] = {"tick": tick, "world": world}
    if "destroy_capital" in change:
        written["destroy_capital"] = change["destroy_capital"]
    return written


def _combinations(parameters: Mapping[str, Sequence[Any]]) -> dict[str, dict[str, Any]]:
    """Name and list every combination, after the unchanged world."""
    arms: dict[str, dict[str, Any]] = {"base": {}}
    for values in itertools.product(*parameters.values()):
        change = dict(zip(parameters, values, strict=True))
        parts = (re.findall(r"[A-Za-z0-9]+", f"{key} {value}") for key, value in change.items())
        name = "_".join("-".join(words) for words in parts)
        if name in arms:
            message = f"two combinations are called {name}"
            raise ValueError(message)
        arms[name] = change
    return arms


def _plain(value: Any) -> Any:
    """Turn a list or an institution into text, which a table can group by."""
    return value if isinstance(value, bool | int | str) else json.dumps(value)


def _estimate(values: NDArray[np.float64]) -> tuple[float, float]:
    """Mean and margin over independent worlds that have a value. One world has no margin."""
    numbers = values[~np.isnan(values)]
    found = _native.estimate(numbers)
    if found is None:
        return float(numbers[0]) if len(numbers) else np.nan, np.nan
    return found[0], found[1]


def _test(values: NDArray[np.float64]) -> float:
    """Two-sided p-value of a zero mean over worlds that have a value; none for fewer than two."""
    found = _native.estimate(values[~np.isnan(values)])
    return np.nan if found is None else found[2]
