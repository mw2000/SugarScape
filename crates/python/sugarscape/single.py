"""One environment out of a vector of one."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any

import gymnasium
import numpy as np

if TYPE_CHECKING:
    from gymnasium.core import RenderFrame
    from gymnasium.vector import VectorEnv


class Single(gymnasium.Env):
    """Plays the only world of a vector environment."""

    def __init__(self, vector: VectorEnv) -> None:
        """Take over a vector environment that holds one world."""
        self.vector = vector
        self.metadata = vector.metadata
        self.render_mode = vector.render_mode
        self.observation_space = vector.single_observation_space
        self.action_space = vector.single_action_space
        self._infos: dict[str, Any] = {}

    def reset(
        self, *, seed: int | None = None, options: dict[str, Any] | None = None
    ) -> tuple[Any, dict[str, Any]]:
        """Found a new world."""
        super().reset(seed=seed)
        observations, infos = self.vector.reset(seed=seed, options=options)
        return observations[0], self._first(infos)

    def step(self, action: Any) -> tuple[Any, float, bool, bool, dict[str, Any]]:
        """Take one decision."""
        observations, rewards, ended, cut, infos = self.vector.step(np.asarray(action)[None])
        infos = self._first(infos)
        return observations[0], float(rewards[0]), bool(ended[0]), bool(cut[0]), infos

    def render(self) -> RenderFrame | None:
        """Return the world's `Frame`, if the render mode is "rgb_array"."""
        frames = self.vector.render()
        return None if frames is None else frames[0]

    def _first(self, infos: dict[str, Any]) -> dict[str, Any]:
        self._infos = {key: value[0] for key, value in infos.items() if not key.startswith("_")}
        return self._infos
