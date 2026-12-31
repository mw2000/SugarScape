"""One agent among neighbors who follow the built-in rule."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any

import numpy as np
from gymnasium import spaces
from gymnasium.vector import AutoresetMode, VectorEnv
from gymnasium.vector.utils import batch_space

from sugarscape.single import Single
from sugarscape.worlds import Actions, Worlds

if TYPE_CHECKING:
    from collections.abc import Mapping, Sequence

    from numpy.typing import NDArray

SEEDS = 2**63


def rendering(metadata: Mapping[str, Any], render_mode: str | None) -> str | None:
    """Return the render mode, if an environment with this metadata has it."""
    if render_mode is not None and render_mode not in metadata["render_modes"]:
        message = f"unknown render mode {render_mode!r}; use one of {metadata['render_modes']}"
        raise ValueError(message)
    return render_mode


class ForagerVectorEnv(VectorEnv):
    """The founder with identity 0, in each of many worlds.

    An episode terminates when the agent dies and is truncated after `ticks`. The step after either
    founds a new world and ignores the action. `infos["action_mask"]` marks open paths; a closed one
    means staying home. With `render_mode="rgb_array"`, `render` paints every world, with the
    agent in red.
    """

    metadata: dict[str, Any] = {
        "render_modes": ["rgb_array"],
        "render_fps": 10,
        "autoreset_mode": AutoresetMode.NEXT_STEP,
    }

    def __init__(
        self,
        config: Mapping[str, Any],
        num_envs: int,
        *,
        ticks: int = 200,
        thrifts: Sequence[int] = (0,),
        markups: Sequence[int] = (0,),
        moves: bool = True,
        render_mode: str | None = None,
        **options: Any,
    ) -> None:
        """Prepare the worlds. `options` are those of `Worlds`."""
        self.render_mode = rendering(self.metadata, render_mode)
        self.num_envs = num_envs
        self.ticks = ticks
        self.worlds = Worlds(config, [0] * num_envs, focus=0, **options)
        self.actions = Actions(self.worlds.paths, tuple(thrifts), tuple(markups), moves)
        shape = (self.worlds.width,)
        self.single_observation_space = spaces.Box(-np.inf, np.inf, shape, np.float32)
        self.single_action_space = spaces.Discrete(self.actions.count)
        self.observation_space = batch_space(self.single_observation_space, num_envs)
        self.action_space = batch_space(self.single_action_space, num_envs)
        self._done = np.zeros(num_envs, dtype=bool)

    def reset(
        self, *, seed: int | None = None, options: dict[str, Any] | None = None
    ) -> tuple[NDArray[np.float32], dict[str, Any]]:
        """Found every world anew."""
        super().reset(seed=seed, options=options)
        for world in range(self.num_envs):
            self._found(world)
        self._done[:] = False
        return self._observe()

    def step(
        self, actions: NDArray[np.integer]
    ) -> tuple[
        NDArray[np.float32], NDArray[np.float64], NDArray[np.bool_], NDArray[np.bool_], dict
    ]:
        """Advance every world by one tick."""
        actions = np.asarray(actions)
        fresh = self._done.copy()
        acting = np.flatnonzero(~fresh)
        rewards = np.zeros(self.num_envs)
        terminated = np.zeros(self.num_envs, dtype=bool)
        # Worlds move together, so finished ones take this step too, before they are replaced.
        rows = np.diff(self.worlds.offsets()).astype(bool)
        gained, alive = self.worlds.step(*self.actions.decode(np.where(fresh, 0, actions)[rows]))
        rewards[rows], terminated[rows] = gained, ~alive
        for world in np.flatnonzero(fresh).tolist():
            self._found(world)
        rewards[fresh], terminated[fresh] = 0.0, False
        truncated = np.zeros(self.num_envs, dtype=bool)
        for world in acting.tolist():
            truncated[world] = not terminated[world] and self.worlds.tick(world) >= self.ticks
        self._done = terminated | truncated
        observations, infos = self._observe()
        return observations, rewards, terminated, truncated, infos

    def render(self) -> tuple[NDArray[np.uint8], ...] | None:
        """Return a `Frame` of every world, if the render mode is "rgb_array"."""
        if self.render_mode is None:
            return None
        return tuple(self.worlds.frame(world, focus=0) for world in range(self.num_envs))

    def _found(self, world: int) -> None:
        self.worlds.reset(int(world), int(self.np_random.integers(SEEDS)))

    def _observe(self) -> tuple[NDArray[np.float32], dict[str, Any]]:
        rows = np.diff(self.worlds.offsets()).astype(bool)
        observations = np.zeros((self.num_envs, self.worlds.width), dtype=np.float32)
        masks = np.zeros((self.num_envs, self.actions.count), dtype=np.int8)
        seen, paths = self.worlds.observe()
        observations[rows], masks[rows] = seen, self.actions.mask(paths)
        return observations, {
            "action_mask": masks,
            "_action_mask": np.ones(self.num_envs, dtype=bool),
        }


class ForagerEnv(Single):
    """`ForagerVectorEnv` with one world."""

    def __init__(self, config: Mapping[str, Any], **options: Any) -> None:
        """Prepare the world. `options` are those of `ForagerVectorEnv`."""
        super().__init__(ForagerVectorEnv(config, 1, **options))

    def action_masks(self) -> NDArray[np.bool_]:
        """Open paths, under the name that maskable algorithms look for."""
        return self._infos["action_mask"].astype(bool)
