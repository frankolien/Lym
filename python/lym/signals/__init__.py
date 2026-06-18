"""Deterministic quant signals — the fast filter of the hybrid brain."""

from .momentum import momentum
from .mean_reversion import mean_reversion
from .combine import combine

__all__ = ["momentum", "mean_reversion", "combine"]
