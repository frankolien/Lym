"""Lym — Python research layer for the FX + crypto trading agent.

This package is the "slow path" of the hybrid brain:

- ``lym.signals``  — fast, deterministic quant signals (momentum, mean-reversion).
- ``lym.llm``      — a Claude-powered reasoning agent for sizing & news.
- ``lym.hybrid``   — combines the two into a single target-weight decision.
- ``lym.bridge``   — runs the Rust backtest core (native module or CLI).

The Rust core (``lym-core``/``lym-engine``) owns the hot execution path; this
layer owns research and judgement.
"""

from .types import Decision, MarketContext, QuantSignal
from .hybrid import HybridStrategy

__all__ = ["Decision", "MarketContext", "QuantSignal", "HybridStrategy"]
__version__ = "0.1.0"
