"""A government that sets policy once per period."""

from __future__ import annotations

import json
from typing import TYPE_CHECKING, Any

import numpy as np
from gymnasium import spaces
from gymnasium.vector import AutoresetMode, VectorEnv
from gymnasium.vector.utils import batch_space

from sugarscape import _native
from sugarscape.forager import SEEDS, rendering
from sugarscape.single import Single
from sugarscape.worlds import Worlds

if TYPE_CHECKING:
    from collections.abc import Callable, Mapping, Sequence

    from numpy.typing import NDArray

    Inhabitants = Callable[[NDArray[np.float32], NDArray[np.bool_]], tuple[NDArray[np.int64], ...]]


class PlannerVectorEnv(VectorEnv):
    """Chooses policies for many worlds.

    Agents follow the built-in rule, or `inhabitants`: a function called once per tick with the
    `blocks` and open paths of every living agent in every world, which returns the arguments of
    `Worlds.step`.

    `choices` maps fields of `[world.government]` to the values the planner may pick from, and
    `objectives` maps names from `OBJECTIVES` to weights. Each step puts a policy into force and
    runs one assessment period. The reward is the weighted score at its end. A world terminates
    when it is extinct and is truncated after `periods`; the step after either founds a new one.
    With `render_mode="rgb_array"`, `render` paints every world.
    """

    metadata: dict[str, Any] = {
        "render_modes": ["rgb_array"],
        "render_fps": 4,
        "autoreset_mode": AutoresetMode.NEXT_STEP,
    }

    def __init__(
        self,
        config: Mapping[str, Any],
        num_envs: int,
        *,
        choices: Mapping[str, Sequence[Any]],
        objectives: Mapping[str, float],
        periods: int = 50,
        inhabitants: Inhabitants | None = None,
        blocks: Sequence[str] = (),
        workers: int = 1,
        render_mode: str | None = None,
    ) -> None:
        """Prepare the worlds."""
        self.render_mode = rendering(self.metadata, render_mode)
        self.num_envs = num_envs
        self.periods = periods
        self._inhabitants = inhabitants
        focus = 0 if inhabitants is None else None
        self.worlds = Worlds(config, [0] * num_envs, focus=focus, blocks=blocks, workers=workers)
        self.choices = {field: list(values) for field, values in choices.items()}
        self._policy = self.worlds.policy(0)
        if not self._policy or not self.choices.keys() <= self._policy.keys():
            message = "the world needs a government with every field in `choices`"
            raise ValueError(message)
        unknown = objectives.keys() - set(_native.OBJECTIVES)
        if unknown:
            message = f"unknown objectives: {sorted(unknown)}"
            raise ValueError(message)
        self._weights = np.array([objectives.get(name, 0.0) for name in _native.OBJECTIVES])
        self._period = self._policy["period"]
        # The indicators, then the share of the episode that has passed.
        shape = (len(_native.INDICATORS) + 1,)
        self.single_observation_space = spaces.Box(-np.inf, np.inf, shape, np.float32)
        counts = [len(values) for values in self.choices.values()]
        self.single_action_space = spaces.MultiDiscrete(counts)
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
        return self._observe(), self._score()

    def step(
        self, actions: NDArray[np.integer]
    ) -> tuple[
        NDArray[np.float32], NDArray[np.float64], NDArray[np.bool_], NDArray[np.bool_], dict
    ]:
        """Put one policy per world into force for a period."""
        fresh = self._done.copy()
        for world, action in enumerate(np.asarray(actions)):
            if not fresh[world]:
                self.worlds.enact(world, json.dumps(self.policy(action)))
        if self._inhabitants is None:
            self.worlds.advance(self._period)
        else:
            # Count the harvest from here on.
            self.worlds.advance(0)
            for _ in range(self._period):
                self.worlds.step(*self._inhabitants(*self.worlds.observe()))
        for world in np.flatnonzero(fresh).tolist():
            self._found(world)
        infos = self._score()
        rewards = np.where(fresh, 0.0, infos["objectives"] @ self._weights)
        worlds = range(self.num_envs)
        terminated = np.array([self.worlds.population(world) == 0 for world in worlds])
        ticks = np.array([self.worlds.tick(world) for world in worlds])
        truncated = ~terminated & (ticks >= self.periods * self._period)
        self._done = terminated | truncated
        return self._observe(), rewards, terminated, truncated, infos

    def policy(self, action: NDArray[np.integer]) -> dict[str, Any]:
        """Return the policy an action stands for."""
        chosen = zip(self.choices.items(), action, strict=True)
        return self._policy | {field: values[index] for (field, values), index in chosen}

    def render(self) -> tuple[NDArray[np.uint8], ...] | None:
        """Return a `Frame` of every world, if the render mode is "rgb_array"."""
        if self.render_mode is None:
            return None
        return tuple(self.worlds.frame(world) for world in range(self.num_envs))

    def _found(self, world: int) -> None:
        self.worlds.reset(int(world), int(self.np_random.integers(SEEDS)))

    def _score(self) -> dict[str, Any]:
        everyone = np.ones(self.num_envs, dtype=bool)
        return {"objectives": self.worlds.objectives(), "_objectives": everyone}

    def _observe(self) -> NDArray[np.float32]:
        length = self.periods * self._period
        passed = [[self.worlds.tick(world) / length] for world in range(self.num_envs)]
        return np.hstack([self.worlds.indicators(), passed]).astype(np.float32)


class PlannerEnv(Single):
    """`PlannerVectorEnv` with one world."""

    def __init__(self, config: Mapping[str, Any], **options: Any) -> None:
        """Prepare the world. `options` are those of `PlannerVectorEnv`."""
        super().__init__(PlannerVectorEnv(config, 1, **options))
