"""Download public statistics and derive the moments that calibrations compare with worlds.

    python data/prepare.py            # download into data/raw/, then derive data/moments.toml
    python data/prepare.py --offline  # derive from the files in data/raw/ alone

Needs only the Python standard library, and never runs a simulation. A download records where each
file came from, when, and its SHA-256 in data/raw/sources.toml; offline, the files must still match
those hashes, so the moments follow from the committed files alone.
"""

from __future__ import annotations

import argparse
import csv
import datetime
import hashlib
import json
import sys
import tomllib
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw"
YEAR = 2024

FED = "Federal Reserve Board, Distributional Financial Accounts"
FED_LICENSE = (
    "Public domain: information on the Board's website may be copied and distributed without "
    "permission, citing the Board (https://www.federalreserve.gov/disclaimer.htm)"
)
WDI = "World Bank, World Development Indicators"
WDI_LICENSE = (
    "CC BY 4.0 (https://datacatalog.worldbank.org/public-licenses#cc-by); the World Bank takes "
    "these series from the UN Population Division's World Population Prospects (CC BY 3.0 IGO)"
)
WDI_API = "https://api.worldbank.org/v2/country/USA/indicator/{}?format=json&per_page=200"

# File name, URL, publisher, and license of every download.
FILES = {
    "dfa-networth-levels.csv": (
        "https://www.federalreserve.gov/releases/z1/dataviz/download/dfa-networth-levels.csv",
        FED,
        FED_LICENSE,
    ),
    **{
        f"wdi-usa-{series}.json": (WDI_API.format(series), WDI, WDI_LICENSE)
        for series in ("SP.DYN.CBRT.IN", "SP.DYN.CDRT.IN", "SP.POP.65UP.TO.ZS")
    },
}


def download() -> None:
    """Fetch every file and write down its provenance."""
    RAW.mkdir(exist_ok=True)
    retrieved = datetime.datetime.now(datetime.UTC).date().isoformat()
    lines = ["# Written by data/prepare.py when it downloaded the files beside it.\n"]
    for name, (url, publisher, license_) in FILES.items():
        request = urllib.request.Request(url, headers={"User-Agent": "sugarscape-data/1"})  # noqa: S310
        with urllib.request.urlopen(request, timeout=60) as response:  # noqa: S310
            body = response.read()
            modified = response.headers.get("Last-Modified", "")
        (RAW / name).write_bytes(body)
        if name.endswith(".json"):
            modified = json.loads(body)[0]["lastupdated"]
        lines.append(
            f"\n[{json.dumps(name)}]\nurl = {json.dumps(url)}\n"
            f"publisher = {json.dumps(publisher)}\n"
            f"license = {json.dumps(license_)}\nretrieved = {json.dumps(retrieved)}\n"
            f"version = {json.dumps(modified)}\nsha256 = {json.dumps(_digest(body))}\n"
        )
    (RAW / "sources.toml").write_text("".join(lines))


def _digest(body: bytes) -> str:
    return hashlib.sha256(body).hexdigest()


def sources() -> dict[str, dict[str, str]]:
    """Provenance of the raw files, after checking that they are the files it describes."""
    recorded = tomllib.loads((RAW / "sources.toml").read_text())
    for name, source in recorded.items():
        if _digest((RAW / name).read_bytes()) != source["sha256"]:
            message = f"data/raw/{name} is not the file that was downloaded; download it again"
            raise SystemExit(message)
    return recorded


def wealth_shares(path: Path) -> dict[str, float]:
    """Shares of household net worth held by wealth groups, averaged over the quarters of YEAR.

    The accounts give levels in millions of dollars for the top 0.1%, the rest of the top 1%, the
    next 9%, the next 40%, and the bottom 50%. A share is a group's net worth over the sum of all
    five in a quarter.
    """
    quarters: dict[str, dict[str, float]] = {}
    with path.open(newline="") as file:
        for row in csv.DictReader(file):
            if row["Date"].startswith(f"{YEAR}:"):
                quarters.setdefault(row["Date"], {})[row["Category"]] = float(row["Net worth"])
    if len(quarters) != 4:
        message = f"expected four quarters of {YEAR}, found {sorted(quarters)}"
        raise SystemExit(message)
    groups = {
        "top_hundredth": ("TopPt1", "RemainingTop1"),
        "top_tenth": ("TopPt1", "RemainingTop1", "Next9"),
        "bottom_half": ("Bottom50",),
    }
    shares = {}
    for name, members in groups.items():
        each = [sum(q[m] for m in members) / sum(q.values()) for q in quarters.values()]
        shares[name] = sum(each) / len(each)
    return shares


def indicator(path: Path) -> float:
    """Value of a World Development Indicator for YEAR."""
    rows = json.loads(path.read_text())[1]
    values = [row["value"] for row in rows if row["date"] == str(YEAR)]
    if len(values) != 1 or values[0] is None:
        message = f"{path.name} has no value for {YEAR}"
        raise SystemExit(message)
    return float(values[0])


def derive() -> str:
    """Derive the text of the moments file from the raw files."""
    recorded = sources()
    shares = wealth_shares(RAW / "dfa-networth-levels.csv")
    per_thousand = "per 1,000 people and year, divided by 1,000"
    moments = [
        (
            "us_birth_rate",
            indicator(RAW / "wdi-usa-SP.DYN.CBRT.IN.json") / 1000,
            "births per person and year",
            f"SP.DYN.CBRT.IN, crude birth rate {per_thousand}",
            "wdi-usa-SP.DYN.CBRT.IN.json",
        ),
        (
            "us_death_rate",
            indicator(RAW / "wdi-usa-SP.DYN.CDRT.IN.json") / 1000,
            "deaths per person and year",
            f"SP.DYN.CDRT.IN, crude death rate {per_thousand}",
            "wdi-usa-SP.DYN.CDRT.IN.json",
        ),
        (
            "us_elderly_share",
            indicator(RAW / "wdi-usa-SP.POP.65UP.TO.ZS.json") / 100,
            "fraction of the population",
            "SP.POP.65UP.TO.ZS, population aged 65 and above as a percentage, divided by 100",
            "wdi-usa-SP.POP.65UP.TO.ZS.json",
        ),
        *(
            (
                f"us_{name}_wealth_share",
                shares[name],
                "fraction of household net worth",
                f"Net worth of {label} over the sum of all groups, mean of the four quarters",
                "dfa-networth-levels.csv",
            )
            for name, label in (
                ("top_tenth", "TopPt1, RemainingTop1 and Next9"),
                ("top_hundredth", "TopPt1 and RemainingTop1"),
                ("bottom_half", "Bottom50"),
            )
        ),
    ]
    lines = [
        "# Written by data/prepare.py from data/raw/. Do not edit; run the script.\n",
        f"# United States, {YEAR}. data/README.md describes every series.\n",
    ]
    for name, value, unit, method, file in moments:
        source = recorded[file]
        lines.append(
            f"\n[{name}]\nvalue = {value!r}\nunit = {json.dumps(unit)}\nyear = {YEAR}\n"
            f"method = {json.dumps(method)}\nsource = {json.dumps(source['publisher'])}\n"
            f"file = {json.dumps(file)}\nversion = {json.dumps(source['version'])}\n"
            f"retrieved = {json.dumps(source['retrieved'])}\nurl = {json.dumps(source['url'])}\n"
            f"license = {json.dumps(source['license'])}\n"
        )
    return "".join(lines)


def main() -> None:
    """Download unless told not to, then write the moments."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--offline", action="store_true", help="use data/raw/ as it is")
    if not parser.parse_args().offline:
        download()
    (HERE / "moments.toml").write_text(derive())
    sys.stdout.write((HERE / "moments.toml").read_text())


if __name__ == "__main__":
    main()
