"""The settings of a world, by the same names as in an experiment file.

Leave out what should keep its default; `defaults()` lists the defaults. Rates are in basis points:
10,000 is one hundred percent. Ranges include both ends, and each agent draws from them.
"""

from __future__ import annotations

import json
from typing import Any, Literal, TypedDict

from sugarscape import _native


class Market(TypedDict, total=False):
    """Auctions of goods for money, open to everyone wherever they are.

    - `rounds`: most auctions per good and tick. A person trades at most one unit in each.
    - `auction`: "uniform" settles all at one price, "discriminatory" each pair at its midpoint.
    - `thrift`: weight of money in preferences, on the scale of metabolism.
    """

    rounds: int
    auction: Literal["uniform", "discriminatory"]
    thrift: int


class Vote(TypedDict):
    """People move a flat income tax by `step` basis points per vote, one per "person" or "cash"."""

    step: int
    by: Literal["person", "cash"]


class Government(TypedDict, total=False):
    """Taxes and transfers.

    - `period`: ticks between assessments.
    - `sales_tax`, `wealth_tax`, `estate_tax`: rates in basis points.
    - `income_tax`: marginal rates as `[from, rate]`, by increasing `from`.
    - `transfer`: money promised per person and period, as far as the treasury reaches.
    - `below`: only people with less money receive the transfer.
    - `mint`: most money created per period to keep the promise.
    - `vote`: lets people set the income tax.
    """

    period: int
    sales_tax: int
    income_tax: list[list[int]]
    wealth_tax: int
    estate_tax: int
    transfer: int
    below: int
    mint: int
    vote: Vote


class Industry(TypedDict, total=False):
    """Firms that hire people. Needs a market.

    - `firms`, `cash`, `capital`: how many, and what each starts with.
    - `productivity`: output per tick of one worker with one unit of capital, in basis points.
    - `depreciation`: share of capital that wears out per tick.
    - `automation`: work of a unit of capital alone, as a share of a worker's, from tick `arrival`.
    - `adjustment`: share by which a firm moves its own price each tick. Zero follows the market.
    - `patience`: ticks without a return before an owner closes a firm. Zero forbids entry and exit.
    - `materials`: parts of a unit of the other good, in basis points below 10000, used up for each
      unit made. Zero means none are needed.
    - `entrants`: most new firms per good and tick.
    """

    firms: int
    cash: int
    capital: int
    productivity: int
    depreciation: int
    automation: int
    arrival: int
    adjustment: int
    patience: int
    entrants: int
    materials: int


class Credit(TypedDict, total=False):
    """A bank that lends to firms by creating money and keeps deposits. Needs an industry.

    - `reserve`: the bank's own money at the start.
    - `leverage`: most loans per unit of its own money.
    - `interest`: charged on debt per tick, in basis points.
    - `collateral`: share of the value of its capital that a firm can owe.
    - `saving`: share of their money that people keep on deposit. Zero means nobody deposits.
    - `deposit_rate`: paid on deposits per tick, in basis points, out of the bank's own money.
    """

    reserve: int
    leverage: int
    interest: int
    collateral: int
    saving: int
    deposit_rate: int


class World(TypedDict, total=False):
    """Everything about a world except its seed.

    - `width`, `height`, `torus`: the map, and whether its edges meet.
    - `agents`: founders, at most one per cell.
    - `capacity`, `regrowth`: units of each good at a peak, and grown per cell and tick.
    - `landscape`: "peaks", or "scattered" for the same cells in random places.
    - `ties`: who wins among equally good cells: "random", or "index" for the first on the map.
    - `wealth`: units of each good per founder, and the price of a child to its parents.
    - `vision`, `metabolism`, `lifespan`: ranges of traits.
    - `mixed_ages`: whether founders start at any age below their lifespan, and not as newborns.
    - `spice`: range of the need for a second good. Without it there is only sugar.
    - `trade`: most barter deals per pair of neighbors and tick.
    - `fertility`: range of ages at which people have children.
    - `inheritance`: whether children receive an estate.
    - `cash`: money per founder. The institutions below need it.
    """

    width: int
    height: int
    torus: bool
    agents: int
    capacity: int
    regrowth: int
    landscape: Literal["peaks", "scattered"]
    ties: Literal["random", "index"]
    wealth: int
    vision: list[int]
    metabolism: list[int]
    lifespan: list[int]
    mixed_ages: bool
    spice: list[int]
    trade: int
    fertility: list[int]
    inheritance: bool
    cash: int
    market: Market
    government: Government
    industry: Industry
    credit: Credit


def defaults() -> dict[str, dict[str, Any]]:
    """Return the settings that apply when none are given: of a world, and of each institution."""
    parts = json.loads(_native.defaults())
    del parts["world"]["seed"]
    return parts
