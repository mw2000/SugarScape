"""Every living agent decides for itself."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any

import numpy as np
from gymnasium import spaces
from gymnasium.utils import seeding
from pettingzoo import ParallelEnv

from sugarscape import _native
from sugarscape.forager import SEEDS, rendering
from sugarscape.worlds import Actions, Worlds

if TYPE_CHECKING:
    from collections.abc import Mapping, Sequence

    from numpy.typing import NDArray


class SocietyEnv(ParallelEnv):
    """One world as a PettingZoo parallel environment.

    Agents are named `agent_<identity>`. The dead terminate and leave; children join `agents` in the
    tick of their birth. `possible_agents` exists only in worlds without births, because nobody
    knows the unborn. `state()` is the planner's view, for centralized training.

    For large populations use `Worlds` directly: the same rows without a dictionary per agent.
    With `render_mode="rgb_array"`, `render` paints the world.
    """

    metadata: dict[str, Any] = {
        "name": "sugarscape_v0",
        "render_modes": ["rgb_array"],
        "render_fps": 10,
        "is_parallelizable": True,
    }

    def __init__(
        self,
        config: Mapping[str, Any],
        *,
        ticks: int = 200,
        thrifts: Sequence[int] = (0,),
        markups: Sequence[int] = (0,),
        moves: bool = True,
        render_mode: str | None = None,
        **options: Any,
    ) -> None:
        """Prepare the world. `options` are those of `Worlds`."""
        self.ticks = ticks
        self.render_mode = rendering(self.metadata, render_mode)
        self.worlds = Worlds(config, [0], **options)
        self.actions = Actions(self.worlds.paths, tuple(thrifts), tuple(markups), moves)
        count = self.actions.count
        self._observation_space = spaces.Dict(
            {
                "observation": spaces.Box(-np.inf, np.inf, (self.worlds.width,), np.float32),
                "action_mask": spaces.Box(0, 1, (count,), np.int8),
            }
        )
        self._spaces: dict[str, spaces.Discrete] = {}
        self.state_space = spaces.Box(-np.inf, np.inf, (len(_native.INDICATORS),), np.float32)
        self.agents: list[str] = self._names()
        if config.get("fertility") is None:
            self.possible_agents = list(self.agents)
        self._random, _ = seeding.np_random()

    def observation_space(self, agent: str) -> spaces.Dict:
        """Return what an agent sees, and which of its actions are open."""
        return self._observation_space

    def action_space(self, agent: str) -> spaces.Discrete:
        """Return an agent's decisions. Each agent samples from its own generator."""
        if agent not in self._spaces:
            self._spaces[agent] = spaces.Discrete(self.actions.count)
        return self._spaces[agent]

    def reset(
        self,
        seed: int | None = None,
        options: dict[str, Any] | None = None,
    ) -> tuple[dict[str, Any], dict[str, dict]]:
        """Found a new world."""
        if seed is not None:
            self._random, _ = seeding.np_random(seed)
        self.worlds.reset(0, int(self._random.integers(SEEDS)))
        self.agents = self._names()
        return self._observe(), {agent: {} for agent in self.agents}

    def step(
        self, actions: Mapping[str, int]
    ) -> tuple[dict[str, Any], dict[str, float], dict[str, bool], dict[str, bool], dict[str, dict]]:
        """Advance one tick. Every living agent must act."""
        acting = self.agents
        if actions.keys() != set(acting):
            message = "give one action per living agent"
            raise ValueError(message)
        decisions = np.array([actions[agent] for agent in acting], dtype=np.int64)
        rewards, alive = self.worlds.step(*self.actions.decode(decisions))
        is_over = self.worlds.tick(0) >= self.ticks
        # Newborns have an observation but have not acted, so they have earned nothing yet.
        self.agents = self._names()
        observations = self._observe()
        for agent in acting:
            observations.setdefault(agent, self._nothing())
        everyone = list(observations)
        gained = dict.fromkeys(everyone, 0.0)
        gained.update(zip(acting, rewards.tolist(), strict=True))
        terminated = dict.fromkeys(everyone, False)
        terminated.update(zip(acting, (~alive).tolist(), strict=True))
        truncated = {agent: is_over and not terminated[agent] for agent in everyone}
        if is_over:
            self.agents = []
        return observations, gained, terminated, truncated, {agent: {} for agent in everyone}

    def render(self) -> NDArray[np.uint8] | None:
        """Return the world's `Frame`, if the render mode is "rgb_array"."""
        return None if self.render_mode is None else self.worlds.frame(0)

    def state(self) -> NDArray[np.float32]:
        """Return `INDICATORS` of the whole society."""
        return self.worlds.indicators()[0].astype(np.float32)

    def _names(self) -> list[str]:
        return [f"agent_{identity}" for identity in self.worlds.identities()]

    def _observe(self) -> dict[str, Any]:
        seen, paths = self.worlds.observe()
        rows = zip(self.agents, seen, self.actions.mask(paths), strict=True)
        return {agent: {"observation": row, "action_mask": mask} for agent, row, mask in rows}

    def _nothing(self) -> dict[str, Any]:
        return {
            "observation": np.zeros(self.worlds.width, dtype=np.float32),
            "action_mask": np.zeros(self.actions.count, dtype=np.int8),
        }
