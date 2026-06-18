"""Shared data types for the Python research layer."""

from __future__ import annotations

from dataclasses import dataclass, field


@dataclass
class MarketContext:
    """A snapshot of an instrument the brain reasons over.

    ``closes`` is oldest-first. ``news`` is an optional list of recent headlines
    the LLM agent can weigh.
    """

    symbol: str
    asset_class: str  # "fx" | "crypto" | "equity"
    closes: list[float]
    news: list[str] = field(default_factory=list)

    @property
    def last_price(self) -> float:
        return self.closes[-1]


@dataclass
class QuantSignal:
    """Output of the deterministic quant layer."""

    value: float  # net signal in [-1, 1]
    confidence: float  # [0, 1]
    components: dict[str, float]  # per-signal contributions


@dataclass
class Decision:
    """Final, sized decision emitted by the hybrid brain.

    ``target_weight`` matches the Rust ``Strategy`` contract: signed exposure as
    a fraction of equity in [-1, 1]. It feeds straight into the engine/backtester.
    """

    target_weight: float
    confidence: float
    rationale: str
    source: str  # "quant" | "hybrid"

    def clamped(self) -> "Decision":
        self.target_weight = max(-1.0, min(1.0, self.target_weight))
        self.confidence = max(0.0, min(1.0, self.confidence))
        return self
