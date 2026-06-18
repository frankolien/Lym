"""Blend individual quant signals into one QuantSignal."""

from __future__ import annotations

import numpy as np

from ..types import QuantSignal
from .momentum import momentum
from .mean_reversion import mean_reversion


def combine(
    closes: list[float] | np.ndarray,
    mom_lookback: int = 20,
    mr_window: int = 20,
    w_mom: float = 0.6,
    w_mr: float = 0.4,
) -> QuantSignal:
    """Weighted blend of momentum and mean-reversion into a net signal.

    Confidence rises with the magnitude of the net signal and falls when the two
    sub-signals disagree (a sign of an unclear regime).
    """
    mom = momentum(closes, mom_lookback)
    mr = mean_reversion(closes, mr_window)

    value = float(np.clip(w_mom * mom + w_mr * mr, -1.0, 1.0))

    # Agreement in [0, 1]: 1 when both point the same way, 0 when opposed.
    agreement = 0.5 * (1.0 + np.sign(mom) * np.sign(mr)) if mom and mr else 0.5
    confidence = float(np.clip(abs(value) * agreement, 0.0, 1.0))

    return QuantSignal(
        value=value,
        confidence=confidence,
        components={"momentum": mom, "mean_reversion": mr, "agreement": float(agreement)},
    )
