"""Which settings matter: designs over ranges of settings, and their analysis."""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

import numpy as np
import pandas as pd

from sugarscape import _native
from sugarscape.experiment import _estimate, experiment

if TYPE_CHECKING:
    from collections.abc import Mapping

    from numpy.typing import NDArray

    from sugarscape.settings import World

# An experiment holds at most this many arms, so larger designs run in parts on the same seeds.
_ARMS_MAX = 999


@dataclass(frozen=True)
class Design:
    """Points in the ranges of some settings, and how to tell from outputs which settings matter.

    `unit` has a row per point and a column per factor, from 0 at the bottom of its range to 1 at
    the top, as run: a factor whose bounds are whole numbers is rounded to one. `settings` holds
    the same points as values of the settings.
    """

    method: str
    factors: dict[str, tuple[float, float]]
    unit: NDArray[np.float64]
    settings: pd.DataFrame
    size: int
    levels: int

    def run(
        self,
        world: World | None = None,
        *,
        metric: str,
        ticks: int,
        replications: int,
        window: int = 1,
        seed: int = 1,
        workers: int | None = None,
    ) -> pd.DataFrame:
        """Run every point on the same consecutive seeds and return one row per point.

        A world is one observation: `mean` averages `metric` over the `worlds` that have it, each
        first averaged over its last `window` ticks to leave a burn-in out, and `margin` is half
        the width of its 95% interval over them. `extinct` counts worlds without people at the
        end, which have no inequality and so leave `worlds`. Points share seeds, and therefore
        most random draws, so differences between them are not hidden by luck.
        """
        names = [f"p{index}" for index in range(len(self.settings))]
        rows = []
        for start in range(0, len(names), _ARMS_MAX):
            part = names[start : start + _ARMS_MAX]
            arms = {
                name: {key: _plain(value) for key, value in point.items()}
                for name, (_, point) in zip(
                    part, self.settings.iloc[start : start + len(part)].iterrows(), strict=True
                )
            }
            results = experiment(
                world,
                ticks=ticks,
                replications=replications,
                arms=arms,
                seed=seed,
                metrics=list(dict.fromkeys([metric, "population"])),
                every=1 if window > 1 else ticks,
                workers=workers,
            )
            values = results.worlds(metric, window=window)
            people = results.worlds("population")
            for name in part:
                own = values[name].to_numpy(np.float64)
                mean, margin = _estimate(own)
                rows.append(
                    {
                        "mean": mean,
                        "margin": margin,
                        "worlds": int((~np.isnan(own)).sum()),
                        "extinct": int((people[name].to_numpy() == 0).sum()),
                    }
                )
        return pd.concat([self.settings, pd.DataFrame(rows)], axis="columns")

    def analyze(
        self, outputs: pd.DataFrame | NDArray[np.float64], *, resamples: int = 1000, seed: int = 1
    ) -> pd.DataFrame:
        """Rank the factors by how much the output depends on them, one row per factor.

        Takes the `mean` column of `run`, or one output per point. A Latin hypercube gives
        Spearman's rank correlation of each factor with the output. Morris screening gives the
        mean effect of moving a factor across its whole range, `absolute`, the mean size of that
        effect, and `deviation`, which is zero when the factor acts alone and in a straight line.
        Sobol indices give the shares of variance a factor explains alone, `first`, and with all
        others, `total`, with 95% bootstrap intervals over the design's rows.
        """
        values = np.asarray(
            outputs["mean"] if isinstance(outputs, pd.DataFrame) else outputs, dtype=np.float64
        )
        if values.shape != (len(self.unit),):
            message = f"expected {len(self.unit)} outputs, one per point"
            raise ValueError(message)
        if np.isnan(values).any():
            first = int(np.flatnonzero(np.isnan(values))[0])
            message = f"point {first} has no output; choose a metric that extinct worlds have"
            raise ValueError(message)
        index = pd.Index(list(self.factors), name="factor")
        count = len(self.factors)
        if self.method == "latin":
            correlation = pd.DataFrame(self.unit, columns=index).corrwith(
                pd.Series(values), method="spearman"
            )
            return pd.DataFrame({"spearman": correlation})
        if self.method == "morris":
            screened = _native.screen(count, self.size, self.levels, self.unit, values)
            return pd.DataFrame(screened, index=index, columns=["mean", "absolute", "deviation"])
        estimated = _native.indices(count, self.size, values, resamples, seed)
        columns = ["first", "first_low", "first_high", "total", "total_low", "total_high"]
        return pd.DataFrame(estimated, index=index, columns=columns)


def latin(factors: Mapping[str, tuple[float, float]], points: int, *, seed: int = 1) -> Design:
    """Cut every factor's range into `points` equal strata and put one point in each."""
    return _design("latin", factors, _native.latin(len(factors), points, seed), points, 0)


def morris(
    factors: Mapping[str, tuple[float, float]],
    trajectories: int,
    *,
    levels: int = 4,
    seed: int = 1,
) -> Design:
    """Screen factors by `trajectories` that each move one factor at a time, on a grid of `levels`.

    Runs `trajectories * (factors + 1)` points.
    """
    unit = _native.morris(len(factors), trajectories, levels, seed)
    return _design("morris", factors, unit, trajectories, levels)


def sobol(factors: Mapping[str, tuple[float, float]], samples: int, *, seed: int = 1) -> Design:
    """Estimate variance-based indices from `samples` rows.

    Runs `samples * (factors + 2)` points.
    """
    return _design("sobol", factors, _native.sobol(len(factors), samples, seed), samples, 0)


def _design(
    method: str,
    factors: Mapping[str, tuple[float, float]],
    unit: NDArray[np.float64],
    size: int,
    levels: int,
) -> Design:
    """Turn unit points into settings, rounding factors with whole bounds."""
    ranges = {name: (low, high) for name, (low, high) in factors.items()}
    columns: dict[str, Any] = {}
    run = unit.copy()
    for column, (name, (low, high)) in enumerate(ranges.items()):
        if not low < high:
            message = f"{name}: the range must have its low end first"
            raise ValueError(message)
        values = low + unit[:, column] * (high - low)
        if isinstance(low, int) and isinstance(high, int):
            values = np.rint(values).astype(np.int64)
            run[:, column] = (values - low) / (high - low)
        columns[name] = values
    return Design(method, ranges, run, pd.DataFrame(columns), size, levels)


def _plain(value: Any) -> Any:
    """Turn a number from a table into one that a setting takes."""
    return value.item() if isinstance(value, np.generic) else value
