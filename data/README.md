# Public data

**Six moments of the United States in 2024, from two public sources that need no account or key, with
every file they came from.** Calibrations read `moments.toml` and nothing else; no simulation fetches
anything, and this script runs no simulation.

```sh
python data/prepare.py            # download again into raw/, then derive moments.toml
python data/prepare.py --offline  # derive moments.toml from the files in raw/ alone
```

The script needs only the Python standard library. A download writes where each file came from, the
publisher's version, the day, and the file's SHA-256 into `raw/sources.toml`. Offline, it refuses
files that do not match those hashes, so the committed moments follow from the committed files. The
publishers revise past values; a new download can change the moments, and the version says which
release they came from.

## Sources

| File | Publisher | Version | License |
| --- | --- | --- | --- |
| `dfa-networth-levels.csv` | Federal Reserve Board, [Distributional Financial Accounts](https://www.federalreserve.gov/releases/z1/dataviz/dfa/) | published 18 Dec 2026, to 2026:Q3 | Public domain; [cite the Board](https://www.federalreserve.gov/disclaimer.htm) |
| `wdi-usa-SP.DYN.CBRT.IN.json` | World Bank, [World Development Indicators](https://datacatalog.worldbank.org/search/dataset/0037712) | updated 16 Dec 2026 | [CC BY 4.0](https://datacatalog.worldbank.org/public-licenses#cc-by) |
| `wdi-usa-SP.DYN.CDRT.IN.json` | same | same | same |
| `wdi-usa-SP.POP.65UP.TO.ZS.json` | same | same | same |

Both licenses allow the files to be redistributed here. The World Bank takes the three demographic
series from the UN Population Division's World Population Prospects, which is CC BY 3.0 IGO. Attribution:
Board of Governors of the Federal Reserve System, Distributional Financial Accounts; World Bank, World
Development Indicators, from UN DESA Population Division, World Population Prospects.

## Moments

| Name | Value | Definition |
| --- | ---: | --- |
| `us_birth_rate` | 0.0106 | Crude birth rate, births per 1,000 people in 2024, divided by 1,000 |
| `us_death_rate` | 0.0090 | Crude death rate, deaths per 1,000 people in 2024, divided by 1,000 |
| `us_elderly_share` | 0.1793 | People aged 65 and over in 2024, as a fraction of all people |
| `us_top_tenth_wealth_share` | 0.6591 | Net worth of the richest 10% of households over all net worth |
| `us_top_hundredth_wealth_share` | 0.2830 | Net worth of the richest 1% of households over all net worth |
| `us_bottom_half_wealth_share` | 0.0259 | Net worth of the poorer half of households over all net worth |

The accounts give net worth in millions of dollars by group: the top 0.1%, the rest of the top 1%,
the next 9%, the next 40%, and the bottom 50% of households ranked by wealth. A share is a group's
net worth over the sum of all five in a quarter, averaged over the four quarters of 2024.

## What the numbers are and the model's are not

- Households own the wealth in the accounts, and people own it in a world. Demographic rates are per
  person.
- Net worth can be negative; holdings in a world cannot. The poorer half's 2.6% is net of debts.
- The rates are per year, and a world's per tick. Comparing them reads a tick as a year, and so does
  the age of 65.
- The United States grows by immigration as well as by births, and a world only by births on land
  of fixed size, so its births and deaths balance in the long run while the country's do not.
