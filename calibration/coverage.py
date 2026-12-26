r"""How often does a calibration's 95% set contain the truth? Repeat it on drawn truths.

    python calibration/coverage.py calibration/recovery.toml --draw 20261227 --cases 20 \
        --search 110001 --truth 150001 --out coverage.csv

For case i, every setting of the truth is drawn in file order by `random.Random(draw).randint` from
its range in `--truths`, the search runs on seeds from `search + 100 i`, and the truth on seeds from
`truth + 100 i`, with the replications of the file. Prints one row per case and setting, then how
often the 95% interval of a setting called identified contains its truth. Takes minutes per case.

With `--test-only`, runs no calibration: only the truth, on both sets of seeds, and applies
Hotelling's test of the targets as restated here, to count how often it rejects the truth. Takes
seconds per case. Needs the package, pandas and numpy.
"""

from __future__ import annotations

import argparse
import math
import random
import re
import sys
import tempfile
import tomllib
from pathlib import Path

import numpy as np
import pandas as pd
import sugarscape as ss

# Ranges of truths away from the edges of the search, as drawn in the first review.
TRUTHS = "lifespan.0=60:90,lifespan.1=105:150,fertility.1=40:55,vision.1=2:9"


def variant(text: str, search: int, truth: int, values: dict[str, int]) -> str:
    """Return a calibration file with other seeds and another truth."""
    lines, section, out = text.splitlines(), "", []
    for line in lines:
        if line.startswith("["):
            section = line.strip()
        if section == "" and re.match(r"seed\s*=", line):
            line = f"seed = {search}"
        elif section == "[truth]" and re.match(r"seed\s*=", line):
            line = f"seed = {truth}"
        elif section == "[truth]" and re.match(r"values\s*=", line):
            pairs = ", ".join(f'"{key}" = {value}' for key, value in values.items())
            line = f"values = {{ {pairs} }}"
        out.append(line)
    return "\n".join(out) + "\n"


def intervals(found: ss.Calibration) -> pd.DataFrame:
    """Each setting's 95% interval and verdict, from either form of the report."""
    table = found.parameters.copy()
    if "lower" not in table:  # Reports before the confidence set gave standard errors.
        table["lower"] = table["estimate"] - 1.96 * table["error"]
        table["upper"] = table["estimate"] + 1.96 * table["error"]
        table["identified"] = table["identified"] & ~table["edge"]
    return table[["truth", "estimate", "lower", "upper", "identified"]]


def beta(a: float, b: float, x: float) -> float:
    """Regularized incomplete beta function, by its continued fraction."""
    if x <= 0.0 or x >= 1.0:
        return float(x >= 1.0)
    if x > (a + 1.0) / (a + b + 2.0):
        return 1.0 - beta(b, a, 1.0 - x)
    logs = math.lgamma(a + b) - math.lgamma(a) - math.lgamma(b) + a * math.log(x)
    front = math.exp(logs + b * math.log(1.0 - x)) / a

    def nonzero(value: float) -> float:
        return value if abs(value) > 1e-300 else 1e-300

    c, d = 1.0, 1.0 / nonzero(1.0 - (a + b) * x / (a + 1.0))
    total = d
    for m in range(1, 300):
        even = m * (b - m) * x / ((a + 2 * m - 1) * (a + 2 * m))
        odd = -(a + m) * (a + b + m) * x / ((a + 2 * m) * (a + 2 * m + 1))
        for term in (even, odd):
            d = 1.0 / nonzero(1.0 + term * d)
            c = nonzero(1.0 + term / c)
            total *= d * c
    return front * total


def f_quantile(probability: float, first: int, second: int) -> float:
    """Quantile of Fisher's F distribution, by bisection."""
    low, high = 0.0, 1e4
    for _ in range(200):
        middle = (low + high) / 2
        if beta(first / 2, second / 2, first * middle / (first * middle + second)) < probability:
            low = middle
        else:
            high = middle
    return (low + high) / 2


def assign(world: dict, setting: str, value: int) -> None:
    """Set a setting such as "vision.1" or "government.sales_tax" in a world table."""
    *path, last = setting.split(".")
    table = world
    for key in path:
        table = table[key]
    if isinstance(table, list):
        table[int(last)] = value
    else:
        table[last] = value


def moments(file: dict, world: dict, seed: int, replications: int) -> pd.DataFrame:
    """Every world's targets, as means over the ticks after settling; worlds that died out drop."""
    targets = [m["metric"] for m in file["moments"] if not m.get("held_out", False)]
    results = ss.experiment(
        world,
        arms={"truth": {}},
        ticks=file["ticks"],
        replications=replications,
        seed=seed,
        metrics=targets,
        every=file["every"],
    )
    settled = results.data[results.data["tick"] > file["settle"]]
    return settled.groupby("seed")[targets].mean().dropna()


def test(file: dict, values: dict[str, int], search: int, truth: int) -> dict[str, float]:
    """Hotelling's statistic of the truth's search worlds against its data worlds."""
    world = {
        key: list(value) if isinstance(value, list) else value
        for key, value in file["world"].items()
    }
    for setting, value in values.items():
        assign(world, setting, value)
    model = moments(file, world, search, file["replications"])
    data = moments(file, world, truth, file["truth"]["replications"])
    worlds, size = len(model), model.shape[1]
    gap = (model.mean() - data.mean()).to_numpy()
    form = float(gap @ np.linalg.solve(model.cov().to_numpy(), gap))
    statistic = form / (1 / worlds + 1 / len(data))
    freedom = worlds - size
    critical = (worlds - 1) * size / freedom * f_quantile(0.95, size, freedom)
    return {"statistic": statistic, "critical": critical, "survivors": worlds}


def main() -> None:
    """Run every case and print the coverage."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("file", type=Path)
    parser.add_argument("--draw", type=int, required=True, help="seed of the drawn truths")
    parser.add_argument("--cases", type=int, required=True)
    parser.add_argument("--search", type=int, required=True, help="first search seed of case 0")
    parser.add_argument("--truth", type=int, required=True, help="first truth seed of case 0")
    parser.add_argument("--truths", default=TRUTHS, help="setting=low:high,... in file order")
    parser.add_argument("--test-only", action="store_true", help="test the truth, without a search")
    parser.add_argument("--out", type=Path, help="write the rows as CSV")
    arguments = parser.parse_args()

    ranges = [part.split("=") for part in arguments.truths.split(",")]
    draw = random.Random(arguments.draw)
    text = arguments.file.read_text()
    rows = []
    with tempfile.TemporaryDirectory() as directory:
        for case in range(arguments.cases):
            values = {}
            for setting, bounds in ranges:
                low, high = map(int, bounds.split(":"))
                values[setting] = draw.randint(low, high)
            seeds = (arguments.search + 100 * case, arguments.truth + 100 * case)
            if arguments.test_only:
                rows.append({"case": case, **values, **test(tomllib.loads(text), values, *seeds)})
                done = pd.DataFrame(rows[-1:])
            else:
                file = Path(directory, f"case{case}.toml")
                file.write_text(variant(text, *seeds, values))
                found = ss.calibrate(file)
                accepted = getattr(found, "truth_accepted", None)
                for setting, row in intervals(found).iterrows():
                    covered = row["lower"] <= row["truth"] <= row["upper"]
                    rows.append(
                        {"case": case, "setting": setting, **row, "covered": covered}
                        | {"truth_accepted": accepted, "survivors": found.survivors}
                    )
                done = pd.DataFrame(rows).query("case == @case")
            sys.stdout.write(done.to_string(index=False, header=case == 0) + "\n")
            sys.stdout.flush()
    table = pd.DataFrame(rows)
    if arguments.out:
        table.to_csv(arguments.out, index=False)
    if arguments.test_only:
        rejected = int((table["statistic"] > table["critical"]).sum())
        sys.stdout.write(f"\nThe test rejects the truth in {rejected} of {len(table)} cases\n")
        return
    named = table[table["identified"].astype(bool)]
    summary = named.groupby("setting", sort=False)["covered"].agg(["sum", "count"])
    summary.loc["all"] = summary.sum()
    sys.stdout.write(f"\nIdentified settings whose 95% interval contains the truth:\n{summary}\n")
    if table["truth_accepted"].notna().any():
        joint = table.groupby("case")["truth_accepted"].first()
        sys.stdout.write(f"Truth inside the 95% set: {int(joint.sum())} of {len(joint)} cases\n")


if __name__ == "__main__":
    main()
