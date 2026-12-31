"""End-to-end checks of the installed package against the public APIs and the command line."""

from __future__ import annotations

import json
import math
import statistics
import subprocess
import sys
import tempfile
import warnings
from pathlib import Path

import numpy as np
import pandas as pd
from gymnasium.utils.env_checker import check_env
from pettingzoo.test import parallel_api_test, parallel_seed_test

from sugarscape import (
    INDICATORS,
    METRICS,
    OBJECTIVES,
    DestroyCapital,
    Economy,
    Exchange,
    ForagerEnv,
    ForagerVectorEnv,
    Inheritance,
    Lending,
    PlannerEnv,
    PlannerVectorEnv,
    Productivity,
    Regrowth,
    Segregation,
    SocietyEnv,
    Sugarscape,
    Trade,
    Worlds,
    calibrate,
    defaults,
    experiment,
    gini,
    latin,
    morris,
    sobol,
)

ECONOMY = {
    "width": 20,
    "height": 20,
    "agents": 60,
    "wealth": 5,
    "metabolism": [1, 2],
    "spice": [1, 2],
    "trade": 2,
    "lifespan": [30, 60],
    "fertility": [8, 40],
    "inheritance": True,
    "cash": 1000,
    "market": {"rounds": 3},
    "government": {"transfer": 100, "period": 5, "income_tax": [[0, 1000]]},
    "industry": {"firms": 3, "cash": 0, "materials": 2000},
    "credit": {"reserve": 5000, "saving": 3000, "deposit_rate": 20},
}
FORAGING = {"width": 16, "height": 16, "agents": 40}
CHOICES = {"income_tax": [[], [[0, 2500]]], "sales_tax": [0, 500, 2000]}
WEIGHTS = {"utilitarian": 1.0, "survival": 2.0}


def refuses(call: object, *arguments: object, **options: object) -> None:
    """Require an ordinary exception, not a crash."""
    try:
        call(*arguments, **options)
    except (ValueError, KeyError, IndexError, OverflowError):
        return
    message = f"{call} accepted {arguments} {options}"
    raise AssertionError(message)


def contracts() -> None:
    """Pass the checkers of Gymnasium and PettingZoo."""
    with warnings.catch_warnings():
        # Unbounded observations and rewards are intended.
        warnings.filterwarnings("ignore", message=".*(infinity|Casting|render).*")
        check_env(ForagerEnv(ECONOMY, thrifts=(0, 1, 16), render_mode="rgb_array"))
        check_env(
            ForagerEnv(ECONOMY, moves=False, thrifts=(0, 9), markups=(0, 5_000)),
            skip_render_check=True,
        )
        planner = PlannerEnv(ECONOMY, choices=CHOICES, objectives=WEIGHTS, periods=6)
        check_env(planner, skip_render_check=True)
        for world in (FORAGING, ECONOMY):
            parallel_api_test(SocietyEnv(world, ticks=60), num_cycles=300)
            parallel_seed_test(lambda world=world: SocietyEnv(world, ticks=40), num_cycles=60)


def rendering() -> None:
    """Paint every environment from the engine's state, without changing its history."""
    watched = ForagerEnv(ECONOMY, ticks=40, render_mode="rgb_array")
    blind = ForagerEnv(ECONOMY, ticks=40)
    assert blind.render() is None
    watched.reset(seed=5)
    blind.reset(seed=5)
    random = np.random.default_rng(4)
    red = np.array([255, 48, 48], dtype=np.uint8)
    for _ in range(40):
        frame = watched.render()
        assert frame is not None
        assert frame.shape == (160, 160, 3)
        assert frame.dtype == np.uint8
        # The agent is red while it lives, and only then.
        alive = bool(np.diff(watched.vector.worlds.offsets())[0])
        assert (frame == red).all(axis=2).any() == alive
        action = random.integers(watched.action_space.n)
        _, _, ended, cut, _ = watched.step(action)
        blind.step(action)
        assert watched.vector.worlds.fingerprint(0) == blind.vector.worlds.fingerprint(0)
        if ended or cut:
            break
    society = SocietyEnv(FORAGING, ticks=5, render_mode="rgb_array")
    society.reset(seed=1)
    assert society.render().shape == (128, 128, 3)
    planners = PlannerVectorEnv(
        ECONOMY, 2, choices=CHOICES, objectives=WEIGHTS, periods=2, render_mode="rgb_array"
    )
    planners.reset(seed=1)
    frames = planners.render()
    assert len(frames) == 2
    assert not np.array_equal(frames[0], frames[1])
    # Below four pixels per cell, an agent fills its cell, so a larger scale repeats pixels.
    worlds = Worlds(FORAGING, [3])
    np.testing.assert_array_equal(
        worlds.frame(0, 3), worlds.frame(0, 1).repeat(3, axis=0).repeat(3, axis=1)
    )


def society() -> None:
    """Follow births and deaths, and match the batch interface underneath."""
    env = SocietyEnv(ECONOMY, ticks=100, thrifts=(0, 2, 8), markups=(0, 10_000))
    observations, _ = env.reset(seed=3)
    twin = Worlds(ECONOMY, [0])
    twin.load(0, env.worlds.snapshot(0))
    random = np.random.default_rng(1)
    born = died = 0
    while env.agents:
        acting = list(env.agents)
        masks = np.array([observations[agent]["action_mask"] for agent in acting])
        chosen = np.array([random.choice(np.flatnonzero(mask)) for mask in masks])
        terms = env.actions.decode(chosen)
        number = terms[0] + env.actions.paths * (
            np.searchsorted((0, 2, 8), terms[1]) + 3 * np.searchsorted((0, 10_000), terms[2])
        )
        np.testing.assert_array_equal(number, chosen)
        rewards, alive = twin.step(*terms)
        observations, gained, ended, _, _ = env.step(dict(zip(acting, chosen, strict=True)))
        assert env.worlds.fingerprint(0) == twin.fingerprint(0)
        assert [gained[agent] for agent in acting] == rewards.tolist()
        assert [not ended[agent] for agent in acting] == alive.tolist()
        born += len(observations) - len(acting)
        died += int((~alive).sum())
        assert env.state().shape == (len(INDICATORS),)
    assert born > 0
    assert died > 0


def vectors() -> None:
    """Match vectors with single environments, whatever the number of threads."""
    random = np.random.default_rng(2)
    options = {"ticks": 50, "thrifts": (0, 4)}
    vector = ForagerVectorEnv(ECONOMY, 5, workers=3, **options)
    serial = ForagerVectorEnv(ECONOMY, 5, **options)
    first, second = vector.reset(seed=9), serial.reset(seed=9)
    done, episodes = np.zeros(5, dtype=bool), 0
    for _ in range(150):
        np.testing.assert_array_equal(first[0], second[0])
        np.testing.assert_array_equal(first[-1]["action_mask"], second[-1]["action_mask"])
        actions = random.integers(vector.single_action_space.n, size=5)
        first, second = vector.step(actions), serial.step(actions)
        _, rewards, terminated, truncated, _ = first
        # The step after an episode founds a world and brings nothing.
        assert not rewards[done].any()
        assert not (terminated | truncated)[done].any()
        done = terminated | truncated
        episodes += done.sum()
        assert not first[0][terminated].any()
    assert episodes > 5

    planners = PlannerVectorEnv(ECONOMY, 3, choices=CHOICES, objectives=WEIGHTS, periods=4)
    planners.reset(seed=5)
    for step in range(1, 11):
        action = planners.action_space.sample()
        _, rewards, terminated, truncated, infos = planners.step(action)
        fresh = step % 5 == 0
        assert truncated.all() == (step % 5 == 4)
        assert not terminated.any()
        scores = dict(zip(OBJECTIVES, infos["objectives"].T, strict=True))
        expected = scores["utilitarian"] + 2 * scores["survival"]
        np.testing.assert_allclose(rewards, 0 if fresh else expected)
        for world in range(3):
            in_force = planners.worlds.policy(world)
            assert fresh or in_force == planners.policy(action[world])

    # Inhabitants who leave everything to the rule are the rule.
    def idle(seen: np.ndarray, _: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        assert seen.shape[1] == 9
        return np.full(len(seen), -1), np.zeros(len(seen), dtype=np.int64)

    options = {"choices": CHOICES, "objectives": WEIGHTS, "periods": 4}
    ruled = PlannerVectorEnv(ECONOMY, 2, **options)
    lived = PlannerVectorEnv(ECONOMY, 2, inhabitants=idle, blocks=("own",), **options)
    ruled.reset(seed=6)
    lived.reset(seed=6)
    for _ in range(6):
        action = ruled.action_space.sample()
        for one, other in zip(ruled.step(action)[:4], lived.step(action)[:4], strict=True):
            np.testing.assert_array_equal(one, other)


def light() -> None:
    """Import and run an economy where the packages for learning are not installed."""
    code = """
import sys
for name in ("gymnasium", "pettingzoo", "matplotlib", "pyarrow"):
    sys.modules[name] = None
import sugarscape
assert sugarscape.Economy(agents=100).run(5).tick == 5
try:
    sugarscape.ForagerEnv
except ImportError as error:
    assert "sugarscape[rl]" in str(error)
else:
    raise AssertionError
"""
    subprocess.run([sys.executable, "-c", code], check=True)


def economy() -> None:
    """Run, branch, change, and look into one economy, and match the batch interface."""
    world = Economy(seed=5, **ECONOMY).run(20)
    twin = Worlds(ECONOMY, [5])
    twin.advance(20)
    assert world.fingerprint == twin.fingerprint(0)
    assert world.snapshot() == twin.snapshot(0)

    # Branches share the past, and then depend only on what is done to them.
    same, taxed, shocked = world.fork(), world.fork(), world.fork()
    taxed.enact(income_tax=[[0, 9_000]])
    assert taxed.world["government"]["transfer"] == 100
    for branch, shock in ((world, 0), (same, 0), (taxed, 0), (shocked, 2)):
        branch.run(15, shock=shock, threads=3)
    assert same.fingerprint == world.fingerprint
    assert len({world.fingerprint, taxed.fingerprint, shocked.fingerprint}) == 3
    past = [branch.history().head(20) for branch in (world, taxed, shocked)]
    pd.testing.assert_frame_equal(past[0], past[1])
    pd.testing.assert_frame_equal(past[0], past[2])
    assert (shocked.history()["sugar_destroyed"] > 0).tolist() == [t == 21 for t in range(1, 36)]

    restored = Economy.restore(world.snapshot())
    assert restored.history().empty
    assert restored.run(5).fingerprint == same.run(5).fingerprint

    # Typed changes reach a running world, and forks of forks replay from the founding.
    capital = world.firms()["capital"]
    ruined = world.fork().intervene(DestroyCapital(5_000))
    kept = capital - np.minimum(capital * 5_000 // 10_000, capital - 1)
    assert ruined.firms()["capital"].tolist() == kept.tolist()
    changes = (Lending(interest=100), Inheritance(allowed=False), Regrowth(2), Trade(0))
    deeper = ruined.run(3).fork().intervene(Productivity(9_000), *changes).run(4, shock=1)
    settings = deeper.world
    assert (settings["credit"]["interest"], settings["credit"]["reserve"]) == (100, 5_000)
    assert (settings["industry"]["productivity"], settings["inheritance"]) == (9_000, False)
    assert (settings["regrowth"], settings["trade"]) == (2, 0)
    assert len(deeper.course["interventions"]) == 6
    assert deeper.course["shocks"] == [{"tick": 38, "amount": 1}]
    for branch in (ruined, deeper, world):
        assert branch.replay().fingerprint == branch.fingerprint
    assert restored.course is None
    refuses(restored.replay)
    refuses(Economy(**FORAGING).intervene, Productivity(10))
    refuses(Economy(**FORAGING).intervene, Lending(leverage=2))
    refuses(world.fork().intervene, Regrowth(0))
    refuses(world.fork().intervene, Trade(10**6))

    # Tables of individuals add up to the aggregates.
    now = world.history().iloc[-1]
    people, firms = world.agents(), world.firms()
    assert len(people) == world.population == now["population"]
    assert people.index.is_monotonic_increasing
    assert (people["cash"].mean(), people["age"].max() <= 60) == (now["mean_cash"], True)
    assert (people["first_parent"] < people.index).all()
    goods = people[["sugar", "spice"]]
    assert math.isclose(goods.sum(axis=1).mean(), now["mean_wealth"])
    assert (goods > 0).all(axis=None)
    assert firms["cash"].sum() == now["tills"]
    assert firms["capital"].sum() == now["capital"]
    assert (firms["good"] == np.where(firms.index % 2 == 0, "sugar", "spice")).all()
    assert firms["good"].nunique() == 2
    assert firms.loc[firms["good"] == "sugar", "stock"].sum() == now["sugar_stocks"]
    assert world.treasury == now["treasury"]
    assert world.bank == {"vault": now["vault"], "deficit": now["deficit"]}
    assert world.land.shape == (2, 20, 20)
    assert (world.land <= world.capacity).all()
    assert world.land[0].sum() == now["sugar_available"]

    # People have emptied the cells they stand on, by row and then column.
    wide = Economy(width=30, height=10, agents=50).run(3)
    standing = wide.agents()
    assert wide.land.shape == (1, 10, 30)
    assert not wide.land[0, standing["y"], standing["x"]].any()

    # Founders of mixed ages are of every age alike.
    crowd = Economy(width=60, height=60, agents=3_000, lifespan=[60, 100], mixed_ages=True).agents()
    fifths = np.histogram(crowd["age"] / crowd["lifespan"], bins=5, range=(0, 1))[0]
    assert all(500 < count < 700 for count in fifths), fifths
    assert (crowd["age"] < crowd["lifespan"]).all()

    # Seldom looking does not change what is seen.
    seldom = Economy(seed=5, **ECONOMY).run(35, every=10).history(["gini", "population"])
    assert seldom["tick"].tolist() == [10, 20, 30, 35]
    often = world.history(["gini", "population"]).set_index("tick").loc[seldom["tick"]]
    pd.testing.assert_frame_equal(seldom, often.reset_index())
    assert list(world.history().columns) == METRICS
    # A world shows what its mechanisms give a meaning, and the rest on request.
    forager = Economy(seed=5, **FORAGING).run(3)
    shown = list(forager.history().columns)
    assert shown == forager.metrics and "gini" in shown and "death_rate" in shown, shown
    assert not {"birth_rate", "sugar_price", "spice_harvested", "treasury"} & set(shown), shown
    assert (forager.history(["birth_rate"])["birth_rate"] == 0).all()

    refuses(Economy, agnets=1)
    refuses(Economy, seed=-1)
    refuses(Economy, agents=0)
    refuses(Economy(**FORAGING).enact, transfer=1)
    refuses(world.enact, period=6)
    refuses(world.history, ["happiness"])
    refuses(world.run, 1, every=0)
    refuses(world.run, 1, threads=0)
    refuses(Economy.restore, world.snapshot()[:-1])


def experiments() -> None:
    """Match experiments with economies run by hand, and estimates with the textbook."""
    arms = {
        "control": {},
        "reform": {"government.transfer": 0, "government.sales_tax": 900},
        "drought": {},
    }
    options = {"ticks": 40, "replications": 4, "seed": 3, "branch": 25, "every": 10}
    options |= {"shocks": {"drought": {30: 3}}}
    results = experiment(ECONOMY, arms=arms, workers=3, **options)
    pd.testing.assert_frame_equal(
        results.data, experiment(ECONOMY, arms=arms, workers=1, **options).data
    )
    assert results.data["tick"].unique().tolist() == [10, 20, 30, 40]
    for seed in range(3, 7):
        control = Economy(seed=seed, **ECONOMY).run(25)
        reform = control.fork().enact(transfer=0, sales_tax=900).run(15)
        drought = control.fork().run(5).run(10, shock=3)
        for arm, world in (("control", control.run(15)), ("reform", reform), ("drought", drought)):
            chosen = (results.data["arm"] == arm) & (results.data["seed"] == seed)
            rows = results.data[chosen].drop(columns=["arm", "seed"])
            seen = world.history().query("tick in (10, 20, 30, 40)")
            pd.testing.assert_frame_equal(rows.reset_index(drop=True), seen.reset_index(drop=True))

    worlds = results.worlds("gini", tick=40)
    gaps = (worlds["reform"] - worlds["control"]).tolist()
    table = results.summary(["gini", "population"])
    row = table.loc[("gini", "reform")]
    assert math.isclose(row["difference"], statistics.mean(gaps))
    # Holm multiplies the smallest of the four p-values by four.
    tested = table["p"].dropna()
    assert math.isclose(table["p_holm"].dropna().min(), min(1.0, 4 * tested.min()))
    # Four worlds leave three degrees of freedom: t = 3.182.
    margin = 3.182 * statistics.stdev(gaps) / 2
    assert math.isclose(row["difference_margin"], margin, rel_tol=1e-3)
    window = results.worlds("gini", tick=40, window=20)["control"]
    late = results.data.query("arm == 'control' and tick >= 30").groupby("seed")["gini"].mean()
    np.testing.assert_allclose(window, late)

    # Arms whose changes extend another's branch off it, and agree with economies changed by hand.
    nested = {
        "ruin": {25: {"destroy_capital": 5_000}},
        "ruin-cheap": {25: {"destroy_capital": 5_000}, 30: {"credit.interest": 100}},
    }
    tree = experiment(
        ECONOMY,
        arms={"control": {}, "ruin": {}, "ruin-cheap": {}},
        interventions=nested,
        ticks=40,
        replications=2,
        seed=3,
        branch=25,
        every=40,
    )
    for seed in (3, 4):
        past = Economy(seed=seed, **ECONOMY).run(25).intervene(DestroyCapital(5_000))
        cheap = past.fork().run(5).intervene(Lending(interest=100)).run(10)
        for arm, world in (("ruin", past.run(15)), ("ruin-cheap", cheap)):
            chosen = (tree.data["arm"] == arm) & (tree.data["seed"] == seed)
            seen = world.history().iloc[-1:].reset_index(drop=True)
            row = tree.data[chosen].drop(columns=["arm", "seed"]).reset_index(drop=True)
            pd.testing.assert_frame_equal(row, seen)
    refuses(
        experiment, ECONOMY, arms={"a": {}, "b": {"width": 30}}, ticks=5, replications=1, branch=2
    )

    # Worlds that die out keep their population of zero and lose their inequality.
    barren = {"width": 10, "height": 10, "agents": 30, "capacity": 1, "metabolism": [4, 4]}
    rich = {"poor": {}, "rich": {"wealth": 200}}
    doomed = experiment(barren, arms=rich, ticks=30, replications=3)
    table = doomed.summary(["gini", "population"])
    assert table.loc[("gini", "poor"), "worlds"] == 0
    assert table.loc[("gini", "rich"), "pairs"] == 0
    # A mean over a window that a world did not live through does not exist either.
    assert doomed.worlds("gini", window=30)["poor"].isna().all()
    assert doomed.worlds("gini", tick=2)["poor"].notna().all()
    assert table.loc[("population", "poor"), "mean"] == 0
    assert table.loc[("population", "rich"), "difference"] == 30

    grid = {"vision": [[1, 1], [1, 6]], "wealth": [5, 50]}
    swept = experiment(FORAGING, parameters=grid, ticks=5, replications=1)
    assert swept.arms == [
        "base",
        "vision-1-1_wealth-5",
        "vision-1-1_wealth-50",
        "vision-1-6_wealth-5",
        "vision-1-6_wealth-50",
    ]
    assert math.isnan(swept.summary(["gini"]).loc[("gini", "base"), "margin"])
    with tempfile.TemporaryDirectory() as directory:
        file = Path(directory, "swept.parquet")
        swept.to_parquet(file)
        assert pd.read_parquet(file)["gini"].tolist() == swept.data["gini"].tolist()
    assert swept.plot("gini", difference=True).get_xlabel() == "tick"

    small = {"ticks": 5, "replications": 2}
    refuses(experiment, FORAGING, **small)
    refuses(experiment, FORAGING, arms={}, **small)
    refuses(experiment, FORAGING, arms={"a": {}}, parameters=grid, **small)
    refuses(experiment, FORAGING, arms={"a": {"wealth.x": 1}}, **small)
    refuses(experiment, FORAGING, arms={"a": {}}, shocks={"b": {1: 1}}, **small)
    refuses(experiment, FORAGING, arms={"a": {}}, metrics=["happiness"], **small)
    refuses(experiment, ECONOMY, arms={"a": {}, "b": {"wealth": 1}}, branch=2, **small)
    refuses(results.worlds, "gini", tick=99)
    assert set(defaults()) == {"world", "market", "government", "industry", "credit"}


def sensitivity() -> None:
    """Recover known answers: strata, the slopes of a sum, and Ishigami's variance shares."""
    design = latin({"a": (0.0, 1.0), "b": (10, 20)}, 50, seed=4)
    assert sorted(np.floor(design.unit[:, 0] * 50).astype(int)) == list(range(50))
    assert design.settings["b"].between(10, 20).all()
    assert design.settings["b"].dtype == np.int64
    assert np.array_equal(design.unit[:, 1], (design.settings["b"] - 10) / 10)
    # Each factor has draws of its own, so adding one leaves the others where they were.
    assert latin({"a": (0.0, 1.0)}, 50, seed=4).unit.tolist() == design.unit[:, :1].tolist()
    assert latin({"a": (0.0, 1.0)}, 50, seed=5).unit.tolist() != design.unit[:, :1].tolist()

    # A sum moves by its slope times the range, the same in every trajectory; a product does not.
    ranges = {"a": (0.0, 2.0), "b": (10.0, 20.0), "c": (0.0, 1.0)}
    design = morris(ranges, 10, seed=2)
    x = design.settings.to_numpy()
    screened = design.analyze(3 * x[:, 0] - 2 * x[:, 1])
    assert np.allclose(screened["mean"], [6.0, -20.0, 0.0], rtol=0, atol=1e-12)
    assert np.allclose(screened["deviation"], 0.0, atol=1e-12)
    assert (design.analyze(x[:, 0] * x[:, 1])["deviation"].iloc[:2] > 0).all()

    # Ishigami's function, whose indices are known exactly (Saltelli and others, 2008).
    design = sobol(dict.fromkeys(("x1", "x2", "x3"), (-math.pi, math.pi)), 4096, seed=3)
    x = design.settings.to_numpy()
    y = np.sin(x[:, 0]) + 7 * np.sin(x[:, 1]) ** 2 + 0.1 * x[:, 2] ** 4 * np.sin(x[:, 0])
    indices = design.analyze(y, resamples=500)
    first, total = [0.3139, 0.4424, 0.0], [0.5576, 0.4424, 0.2437]
    assert ((indices["first_low"] <= first) & (first <= indices["first_high"])).all(), indices
    assert ((indices["total_low"] <= total) & (total <= indices["total_high"])).all(), indices

    # Points share seeds, also across the parts of a design too large for one experiment.
    small = {"width": 6, "height": 6, "agents": 8}
    design = latin({"wealth": (1, 30), "regrowth": (1, 4)}, 1001, seed=5)
    outputs = design.run(small, metric="gini", ticks=3, replications=2, seed=9)
    assert len(outputs) == 1001
    assert (outputs["worlds"] == 2).all()
    last = {key: int(value) for key, value in design.settings.iloc[1000].items()}
    alone = experiment(small, arms={"last": last}, ticks=3, replications=2, seed=9)
    assert outputs["mean"].iloc[1000] == alone.worlds("gini")["last"].mean()

    # Worlds without people have no inequality, and say so.
    doomed = {"width": 6, "height": 6, "agents": 8, "lifespan": [1, 2]}
    design = morris({"wealth": (1, 30)}, 2)
    outputs = design.run(doomed, metric="gini", ticks=5, replications=3)
    assert (outputs["extinct"] == 3).all() and (outputs["worlds"] == 0).all()
    refuses(design.analyze, outputs)
    refuses(design.analyze, np.zeros(3))
    refuses(latin, {"a": (1, 1)}, 4)
    refuses(sobol, {"a": (0, 1)}, 1)


def classics() -> None:
    """Run the published models, and recount what they report."""
    assert math.isclose(gini([8, 0, 3, 1]), 26 / 48)
    market = Exchange(people=5_001, money=4, seed=1).run(200)
    assert market.money.sum() == 4 * 5_001
    assert abs(gini(market.money) - 5 / 9) < 0.02
    taxed = Exchange(people=101, money=1_000, stake=0.1, tax=0.02, seed=1).run(50)
    assert taxed.money.sum() + taxed.pot == 101_000
    assert (taxed.money != Exchange(people=101, money=1_000, stake=0.1, seed=1).run(50).money).any()

    town = Segregation(rows=9, columns=14, people=80, demand=1 / 2, seed=3).run()
    cells = np.pad(town.cells, 1)
    assert town.cells.shape == (9, 14)
    counts = []
    for row, column in np.argwhere(cells > 0):
        around = np.delete(cells[row - 1 : row + 2, column - 1 : column + 2], 4)
        color = cells[row, column]
        counts.append([(around == color).sum(), ((around > 0) & (around != color)).sum()])
    assert sorted(counts) == sorted(town.neighbors.tolist())
    same, both = np.array(counts)[:, 0], np.sum(counts, axis=1)
    assert (2 * same >= both).all()
    assert math.isclose(town.like, same.sum() / both.sum())
    by_count = Segregation(rows=9, columns=14, people=80, demand=[1, 1, 2, 2, 3, 3, 4, 4], seed=3)
    np.testing.assert_array_equal(by_count.run().cells, town.cells)

    # First homes are fair: a third of 900 people lands on each of three cells, give or take.
    alone = [
        Segregation(rows=1, columns=3, people=1, demand=0, seed=s).cells[0] for s in range(900)
    ]
    assert all(240 < count < 360 for count in np.sum(alone, axis=0))

    refuses(Exchange, people=1, money=1)
    refuses(Exchange, people=2, money=1, stake=1.5)
    refuses(Exchange, people=2, money=1, tax=1e-9)
    refuses(Segregation, rows=2, columns=2, people=4, demand=0.5)
    refuses(Segregation, rows=2, columns=2, people=2, demand=[1, 3, 1, 1, 1, 1, 1, 1])


def sugarscape() -> None:
    """Check the book's sugarscape where its random draws matter: traits, places, and ties."""
    capacity = Sugarscape().capacity
    assert capacity.shape == (50, 50)
    rows, columns = np.indices((50, 50))
    distance = np.minimum(
        np.hypot(rows - 9.5, columns - 38.5), np.hypot(rows - 33.5, columns - 14.5)
    )
    assert (capacity == np.digitize(-distance, [-24, -16, -11, -6])).all()

    # Endowments are whole numbers from 5 to 25, so their Gini coefficient is 440 / 63 / 30, the
    # book's "about 0.230" at the start of Animation II-4.
    founders = [Sugarscape(seed=seed) for seed in range(1, 201)]
    endowments = np.concatenate([society.wealth for society in founders])
    assert set(np.unique(endowments)) == set(range(5, 26))
    assert abs(gini(endowments) - 440 / 63 / 30) < 0.003
    assert all(len(np.unique(society.places, axis=0)) == 250 for society in founders)

    # Who dies of age after one move is replaced on any free cell, as often in each quarter.
    newcomers = Sugarscape(people=1, lifespan=(1, 1), seed=1)
    quarters = np.zeros((2, 2))
    for _ in range(4_000):
        row, column = newcomers.run(1).places[0]
        quarters[row // 25, column // 25] += 1
    assert (abs(quarters - 1_000) < 4 * math.sqrt(4_000 * 3 / 16)).all(), quarters

    # On full land somebody who sees one cell takes the richest neighbor, and among equally rich
    # ones each as often. Restated here from the map alone.
    chosen, expected, ties = 0, 0.0, 0
    for seed in range(1, 3_001):
        alone = Sugarscape(people=1, vision=(1, 1), endowment=(99, 99), growback=4, seed=seed)
        [[_, start, end, _, _]] = alone.run(1).turns
        row, column = divmod(int(start), 50)
        around = [((row - 1) % 50, column), (row, (column + 1) % 50)]
        around += [((row + 1) % 50, column), (row, (column - 1) % 50)]
        richest = max(capacity[cell] for cell in around)
        if richest <= capacity[row, column]:
            assert end == start
            continue
        best = sorted(r * 50 + c for r, c in around if capacity[r, c] == richest)
        assert end in best
        if len(best) > 1:
            ties += 1
            chosen += end == best[0]
            expected += 1 / len(best)
    assert ties > 100
    assert abs(chosen - expected) < 4 * math.sqrt(ties / 4), (chosen, expected, ties)

    society = Sugarscape(seed=2).run(30)
    turns = society.turns
    assert sorted(turns[:, 0]) == list(range(250))
    assert len(society.wealth) == 250
    assert ((society.vision >= 1) & (society.vision <= 6)).all()
    assert ((society.lifespan >= 60) & (society.lifespan <= 100)).all()
    assert (society.age < society.lifespan).all()
    assert (society.land <= capacity).all()
    # Without rule R the dead leave, and nobody dies of age.
    immortal = Sugarscape(people=400, lifespan=None, seed=2).run(2)
    living = len(immortal.wealth)
    fates = immortal.run(1).turns[:, 4]
    assert len(fates) == living
    assert len(immortal.wealth) == living - np.count_nonzero(fates) < 400
    assert (immortal.lifespan == 0).all()
    assert (fates < 2).all()

    refuses(Sugarscape, people=0)
    refuses(Sugarscape, people=2_501)
    refuses(Sugarscape, vision=(0, 6))
    refuses(Sugarscape, metabolism=(3, 2))
    refuses(Sugarscape, lifespan=(0, 1))
    refuses(Sugarscape, growback=5)


def command_line(program: str) -> None:
    """Reach the states that the command line records, tick by tick from the same seeds."""
    rows = [
        f"{key} = {json.dumps(value)}"
        for key, value in ECONOMY.items()
        if not isinstance(value, dict)
    ]
    study = "\n".join(
        [
            'version = 1\nname = "bridge"\nticks = 60\nseed = 4\nreplications = 2\n[world]',
            *rows,
            "market = { rounds = 3 }",
            "government = { transfer = 100, period = 5, income_tax = [[0, 1000]] }",
            "industry = { firms = 3, cash = 0, materials = 2000 }",
            "credit = { reserve = 5000, saving = 3000, deposit_rate = 20 }",
            '[[arms]]\nname = "only"\n',
        ]
    )
    with tempfile.TemporaryDirectory() as directory:
        file = Path(directory, "bridge.toml")
        file.write_text(study)
        subprocess.run([program, "run", file, "--out", directory], check=True, capture_output=True)
        arm = Path(directory, "bridge", "only")
        runs = json.loads((arm / "manifest.json").read_text())["runs"]
        worlds = Worlds(ECONOMY, [run["seed"] for run in runs])
        worlds.advance(50)
        assert [worlds.fingerprint(w) for w in (0, 1)] == [
            run["checkpoints"][0]["fingerprint"] for run in runs
        ]
        # A policy that leaves everything to the rule is the rule.
        for _ in range(10):
            worlds.step(np.full(len(worlds.identities()), -1))
        assert [worlds.snapshot(w) for w in (0, 1)] == [
            (arm / f"{run['seed']}.snapshot").read_bytes() for run in runs
        ]
        # The files hold what an experiment in memory returns, with zeros for what is missing.
        inside = experiment(ECONOMY, arms={"only": {}}, ticks=60, replications=2, seed=4)
        for seed, rows in inside.data.groupby("seed"):
            written = pd.read_parquet(arm / f"{seed}.parquet")
            assert list(written.columns) == METRICS
            np.testing.assert_array_equal(written, rows[METRICS].fillna(0))


def classic_table(program: str) -> None:
    """Recompute a table of the command line from markets run by hand."""
    study = """
version = 1
ticks = 10
settle = 4
every = 2
seed = 7
replications = 3
[[arms]]
name = "market"
exchange = { people = 30, money = 20, rule = { stake = 3000 }, tax = 50000 }
"""
    worlds = []
    for seed in (7, 8, 9):
        market = Exchange(people=30, money=20, stake=0.3, tax=0.05, seed=seed).run(4)
        worlds.append(statistics.mean(gini(market.run(2).money) for _ in range(3)))
    with tempfile.TemporaryDirectory() as directory:
        file = Path(directory, "market.toml")
        file.write_text(study)
        done = subprocess.run([program, "classic", file], check=True, capture_output=True)
    [line] = [row.split() for row in done.stdout.decode().splitlines() if "gini" in row]
    # Three worlds leave two degrees of freedom: t = 4.303.
    margin = 4.303 * statistics.stdev(worlds) / math.sqrt(3)
    expected = [f"{statistics.mean(worlds):.4f}", f"{margin:.4f}"]
    assert [line[1], line[3]] == expected, (line, expected)


def sugarscape_table(program: str) -> None:
    """Recompute the command line's table of the book's sugarscape from Python."""
    study = """
version = 1
ticks = 40
settle = 20
every = 10
seed = 3
replications = 3
[[arms]]
name = "scape"
sugarscape = { people = 300, vision = [1, 6], metabolism = [1, 4], endowment = [5, 25] }
"""
    worlds = {"people": [], "gini": [], "vision": [], "metabolism": []}
    for seed in (3, 4, 5):
        scape = Sugarscape(people=300, lifespan=None, seed=seed).run(20)
        outcomes = {name: [] for name in worlds}
        for _ in range(2):
            scape.run(10)
            outcomes["people"].append(len(scape.wealth))
            outcomes["gini"].append(gini(scape.wealth))
            outcomes["vision"].append(scape.vision.mean())
            outcomes["metabolism"].append(scape.metabolism.mean())
        for name, values in outcomes.items():
            worlds[name].append(statistics.mean(values))
    with tempfile.TemporaryDirectory() as directory:
        file = Path(directory, "scape.toml")
        file.write_text(study)
        done = subprocess.run([program, "classic", file], check=True, capture_output=True)
    rows = {row.split()[0]: row.split() for row in done.stdout.decode().splitlines()[1:]}
    for name, values in worlds.items():
        # Three worlds leave two degrees of freedom: t = 4.303.
        margin = 4.303 * statistics.stdev(values) / math.sqrt(3)
        expected = [f"{statistics.mean(values):.4f}", f"{margin:.4f}"]
        assert [rows[name][1], rows[name][3]] == expected, (rows[name], expected)


def refusals() -> None:
    """Turn bad input into exceptions and keep going."""
    refuses(Worlds, {"width": 0}, [1])
    refuses(Worlds, {"agnets": 1}, [1])
    refuses(Worlds, {"width": 2048, "height": 2048, "agents": 2**21, "cash": 2**24}, [1])
    refuses(Worlds, FORAGING, [-1])
    refuses(Worlds, FORAGING, [1], reach=0)
    refuses(Worlds, FORAGING, [1], blocks=["everything"])
    refuses(Worlds, FORAGING, [1], reward="fame")
    refuses(Worlds, FORAGING, [1], workers=0)
    refuses(PlannerEnv, FORAGING, choices=CHOICES, objectives=WEIGHTS)
    refuses(PlannerEnv, ECONOMY, choices={"mint": [1], "tax": [2]}, objectives=WEIGHTS)
    refuses(PlannerEnv, ECONOMY, choices=CHOICES, objectives={"glory": 1.0})
    refuses(ForagerEnv, FORAGING, render_mode="human")
    refuses(SocietyEnv, FORAGING, render_mode="ansi")
    worlds = Worlds(FORAGING, [1])
    before = worlds.fingerprint(0)
    stay = np.zeros(40, dtype=np.int64)
    refuses(worlds.step, stay[1:])
    refuses(worlds.step, stay - 2)
    refuses(worlds.step, stay, stay + 1)
    refuses(worlds.step, stay, stay[1:])
    refuses(worlds.step, stay, stay, stay + 1)
    refuses(Worlds(ECONOMY, [1]).step, np.zeros(60, int), None, np.full(60, 2**21))
    refuses(worlds.load, 0, b"SGRS")
    refuses(worlds.load, 0, Worlds(ECONOMY, [1]).snapshot(0))
    refuses(worlds.reset, 1, 1)
    refuses(worlds.enact, 0, "{}")
    refuses(worlds.frame, 0, 0)
    refuses(worlds.frame, 0, 33)
    refuses(worlds.frame, 1)
    assert worlds.fingerprint(0) == before
    # A closed path means staying home.
    twin = Worlds(FORAGING, [1])
    _, paths = worlds.observe()
    closed = np.where(paths.all(axis=1), 0, paths.argmin(axis=1))
    worlds.step(closed)
    twin.step(stay)
    assert worlds.fingerprint(0) == twin.fingerprint(0)


def calibration(program: str) -> None:
    """Find what the command line finds, and keep held-out moments out of the search."""
    design = """version = 1
name = "small"
data = "moments.toml"
ticks = 120
settle = 60
every = 3
seed = 1
replications = 4
design = 4
starts = 1
[world]
width = 20
height = 20
agents = 60
mixed_ages = true
lifespan = [30, 60]
fertility = [10, 30]
vision = [1, 6]
[[parameters]]
setting = "lifespan.0"
low = 20
high = 40
[[parameters]]
setting = "vision.1"
low = 1
high = 6
[[moments]]
metric = "death_rate"
data = "deaths"
[[moments]]
metric = "gini"
data = "gini"
[[moments]]
metric = "birth_rate"
data = "births"
held_out = true
"""
    with tempfile.TemporaryDirectory() as directory:
        file = Path(directory, "small.toml")
        file.write_text(design)
        data = "[deaths]\nvalue = 0.02\n[gini]\nvalue = 0.4\n[births]\nvalue = 0.5\nyear = 2024\n"
        Path(directory, "moments.toml").write_text(data)
        printed = subprocess.run(
            [program, "calibrate", file, "--jobs", "2"], check=True, capture_output=True, text=True
        ).stdout
        found = calibrate(file, workers=3)
        for setting, row in found.parameters.iterrows():
            line = next(line for line in printed.splitlines() if line.startswith(f"{setting} "))
            cells = line.split()
            assert cells[4] == str(row["estimate"]), (line, row)
            bounds = "-" if pd.isna(row["lower"]) else f"{row['lower']}-{row['upper']}"
            assert cells[5].rstrip("*") == bounds, (line, row)
            assert row["edge"] == cells[5].endswith("*")
            assert row["identified"] == (cells[6] == "yes"), (line, row)
        assert f"objective {found.objective:.4f}" in printed
        assert list(found.moments.index) == ["death_rate", "gini", "birth_rate"]
        assert found.moments["held_out"].tolist() == [False, False, True]
        assert found.moments.loc["birth_rate", "data"] == 0.5
        assert not found.moments.loc["birth_rate", "inside"]
        assert set(found.effects.index.get_level_values("metric")) == {"death_rate", "gini"}
        assert list(found.evaluations.columns) == [
            "lifespan.0",
            "vision.1",
            "objective",
            "survivors",
            "statistic",
            "accepted",
            "note",
        ]
        assert found.accepted == int(found.evaluations["accepted"].sum())
        assert found.truth_objective is None and found.truth_accepted is None
        assert found.data_worlds == 1 and found.worlds == 4
        # Changing what a held-out moment says changes nothing that was searched.
        Path(directory, "moments.toml").write_text(data.replace("0.5", "0.001"))
        again = calibrate(file)
        pd.testing.assert_frame_equal(again.parameters, found.parameters)
        pd.testing.assert_frame_equal(again.evaluations, found.evaluations)
        refuses(calibrate, Path(directory, "missing.toml"))
        file.write_text(design.replace('data = "gini"', 'data = "wealth"'))
        refuses(calibrate, file)


def main() -> None:
    """Run every check. The argument is the path of the `sugarscape` program."""
    [program] = sys.argv[1:]
    checks = (
        light,
        economy,
        experiments,
        sensitivity,
        classics,
        sugarscape,
        contracts,
        rendering,
        society,
        vectors,
    )
    for check in (*checks, refusals):
        check()
        print("ok  ", check.__name__)
    for check in (command_line, classic_table, sugarscape_table, calibration):
        check(program)
        print("ok  ", check.__name__)


if __name__ == "__main__":
    main()
