"""Schelling's model in Mesa, by the rules of `sugarscape benchmark --workload segregation`.

    python segregation_mesa.py AGENTS TICKS SEED

Four people to five cells on a square board with edges, as many of each color as the board allows.
In every tick everyone takes a turn in random order; whoever then has neighbors and fewer than two
in five of them like themselves moves to an empty cell drawn uniformly. Mesa's own example differs:
it judges everyone before the tick, and makes people without neighbors move.

Prints one JSON line with the same fields as the Rust benchmark. Mesa's random numbers differ from
ours, so compare `like`, the final share of like neighbors, across seeds rather than run by run.
"""

import json
import math
import resource
import sys
import time

import mesa
from mesa.discrete_space import CellAgent, OrthogonalMooreGrid


class Resident(CellAgent):
    def __init__(self, model, cell, color):
        super().__init__(model)
        self.cell = cell
        self.color = color

    def counts(self):
        neighbors = self.cell.neighborhood.agents
        like = sum(1 for other in neighbors if other.color == self.color)
        return like, len(neighbors)

    def step(self):
        like, total = self.counts()
        if total and 5 * like < 2 * total:
            self.cell = self.model.grid.select_random_empty_cell()
            self.model.moves += 1


class Town(mesa.Model):
    def __init__(self, agents, seed):
        super().__init__(rng=seed)
        cells = math.ceil(agents * 5 / 4)
        side = math.isqrt(cells) + (math.isqrt(cells) ** 2 < cells)
        self.grid = OrthogonalMooreGrid((side, side), torus=False, capacity=1, random=self.random)
        self.moves = 0
        homes = self.random.sample(list(self.grid.all_cells), agents)
        for person, cell in enumerate(homes):
            Resident(self, cell, person % 2)

    def step(self):
        self.agents.shuffle_do("step")


def main():
    agents, ticks, seed = (int(value) for value in sys.argv[1:4])
    town = Town(agents, seed)
    started = time.perf_counter()
    for _ in range(ticks):
        town.step()
    stepping = time.perf_counter() - started
    like = total = 0
    for resident in town.agents:
        same, all_ = resident.counts()
        like, total = like + same, total + all_
    print(
        json.dumps(
            {
                "framework": f"mesa {mesa.__version__}",
                "agents": agents,
                "ticks": ticks,
                "agent_steps_per_second": agents * ticks / stepping,
                "ticks_per_second": ticks / stepping,
                "moves": town.moves,
                "like": like / max(total, 1),
                # Kibibytes on Linux, for the whole interpreter.
                "peak_rss_bytes": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss * 1024,
            }
        )
    )


if __name__ == "__main__":
    main()
