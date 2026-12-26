"""Solve for the long-run distribution of the taxed Yard-Sale model, without simulating anything.

Equation 53 of Boghosian, Devitt-Lee, Johnson, Li, Marcq and Wang, "Oligarchy as a phase transition"
(https://arxiv.org/abs/1511.00770): in units of mean wealth, the density P satisfies

    d/dw [(B + w^2 A / 2) P] = tau (1 - w) P

with A the share of people above w, and B the integral of x^2 P / 2 below w. Needs NumPy.
"""

import numpy as np


def integral(values: np.ndarray, at: np.ndarray) -> np.ndarray:
    """Integrate from the left end up to every point, by trapezoids."""
    return np.concatenate([[0], np.cumsum((values[1:] + values[:-1]) / 2 * np.diff(at))])


def gini(tau: float, points: int = 40_001) -> tuple[float, float]:
    """Return the Gini coefficient, and the mean, which must come out as 1."""
    w = np.geomspace(1e-4, 60, points)
    density = np.exp(-(np.log(w) ** 2)) / w
    for _ in range(1_000):
        density /= integral(density, w)[-1]
        above = np.maximum(1 - integral(density, w), 0)
        spread = integral(density * w**2 / 2, w) + w**2 / 2 * above + 1e-300
        exponent = integral(tau * (1 - w) / spread, w) - np.log(spread)
        solution = np.exp(exponent - exponent.max())
        solution /= integral(solution, w)[-1]
        change = integral(np.abs(solution - density), w)[-1]
        density = (density + solution) / 2
        if change < 1e-10:
            break
    mean = integral(density * w, w)[-1]
    lorenz = integral(density * w, w) / mean
    return 1 - 2 * integral(lorenz * density, w)[-1], mean


if __name__ == "__main__":
    print("tau     equation  published fit  mean")
    for tau in (0.1, 0.2, 0.5, 1, 2, 5, 10):
        solved, mean = gini(tau)
        print(f"{tau:<7} {solved:.4f}    {1 / (1 + 2.3682 * tau**0.5943):.4f}         {mean:.4f}")
