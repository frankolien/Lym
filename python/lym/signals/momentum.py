"""Momentum signal: trade in the direction of recent return."""

from __future__ import annotations

import numpy as np


def momentum(closes: list[float] | np.ndarray, lookback: int = 20) -> float:
    """Return a momentum signal in [-1, 1].

    Computes the trailing ``lookback``-bar return and squashes it with ``tanh``
    so large moves saturate rather than blow up the position.
    """
    arr = np.asarray(closes, dtype=float)
    if arr.size <= lookback or arr[-lookback - 1] == 0:
        return 0.0
    ret = arr[-1] / arr[-lookback - 1] - 1.0
    # Scale so a ~2% move over the lookback maps to a strong signal.
    return float(np.tanh(ret / 0.02))
