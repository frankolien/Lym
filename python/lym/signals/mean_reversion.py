"""Mean-reversion signal: fade extension away from a rolling mean."""

from __future__ import annotations

import numpy as np


def mean_reversion(closes: list[float] | np.ndarray, window: int = 20) -> float:
    """Return a mean-reversion signal in [-1, 1].

    Measures how many standard deviations the last close sits from its rolling
    mean (a z-score), then returns the *negative* (faded) value: stretched-high
    prices give a short signal, stretched-low prices a long signal.
    """
    arr = np.asarray(closes, dtype=float)
    if arr.size < window:
        return 0.0
    window_slice = arr[-window:]
    mean = window_slice.mean()
    std = window_slice.std(ddof=1)
    if std == 0:
        return 0.0
    z = (arr[-1] - mean) / std
    # Fade: high z -> short. Divide so a 2-sigma stretch is a strong fade.
    return float(-np.tanh(z / 2.0))
