"""Deterministic artificial economies for research."""

from __future__ import annotations

import importlib
from typing import TYPE_CHECKING, Any

from sugarscape._native import INDICATORS, METRICS, MODEL_VERSION, OBJECTIVES, trace
from sugarscape.calibration import Calibration, calibrate
from sugarscape.classics import Exchange, Segregation, Sugarscape, gini
from sugarscape.economy import Economy
from sugarscape.experiment import Results, experiment
from sugarscape.interventions import (
    Automation,
    DestroyCapital,
    Entry,
    Inheritance,
    Intervention,
    Lending,
    Policy,
    Productivity,
    Regrowth,
    Trade,
)
from sugarscape.sensitivity import Design, latin, morris, sobol
from sugarscape.settings import (
    Credit,
    Government,
    Industry,
    Market,
    Vote,
    World,
    defaults,
)
from sugarscape.worlds import Actions, Worlds

if TYPE_CHECKING:
    from sugarscape.forager import ForagerEnv, ForagerVectorEnv
    from sugarscape.planner import PlannerEnv, PlannerVectorEnv
    from sugarscape.society import SocietyEnv

__all__ = [
    "INDICATORS",
    "METRICS",
    "MODEL_VERSION",
    "OBJECTIVES",
    "Actions",
    "Automation",
    "Calibration",
    "Credit",
    "Design",
    "DestroyCapital",
    "Economy",
    "Entry",
    "Exchange",
    "ForagerEnv",
    "ForagerVectorEnv",
    "Government",
    "Industry",
    "Inheritance",
    "Intervention",
    "Lending",
    "Market",
    "PlannerEnv",
    "PlannerVectorEnv",
    "Policy",
    "Productivity",
    "Regrowth",
    "Results",
    "Segregation",
    "SocietyEnv",
    "Sugarscape",
    "Trade",
    "Vote",
    "World",
    "Worlds",
    "calibrate",
    "defaults",
    "experiment",
    "gini",
    "latin",
    "morris",
    "sobol",
    "trace",
]

# Reinforcement learning needs packages that other research does not.
_ENVIRONMENTS = {
    "ForagerEnv": "forager",
    "ForagerVectorEnv": "forager",
    "PlannerEnv": "planner",
    "PlannerVectorEnv": "planner",
    "SocietyEnv": "society",
}


def __getattr__(name: str) -> Any:
    """Import an environment when it is first used."""
    if name not in _ENVIRONMENTS:
        message = f"module 'sugarscape' has no attribute {name!r}"
        raise AttributeError(message)
    try:
        module = importlib.import_module(f"sugarscape.{_ENVIRONMENTS[name]}")
    except ModuleNotFoundError as error:
        message = f"{name} needs {error.name}: pip install 'sugarscape[rl]'"
        raise ImportError(message) from error
    return getattr(module, name)
