"""Demo: run the hybrid brain on a synthetic price series.

    python python/examples/run_hybrid.py

Works with no API key (falls back to a quant-only decision). Set
ANTHROPIC_API_KEY to engage the Claude reasoning agent for sizing.
"""

from __future__ import annotations

import numpy as np

from lym import HybridStrategy, MarketContext


def synthetic_closes(n: int = 300, start: float = 1.10, seed: int = 7) -> list[float]:
    rng = np.random.default_rng(seed)
    rets = 0.00005 + 0.004 * rng.standard_normal(n)
    return list(start * np.cumprod(1.0 + rets))


def main() -> None:
    closes = synthetic_closes()
    ctx = MarketContext(
        symbol="EUR_USD",
        asset_class="fx",
        closes=closes,
        news=[
            "ECB holds rates; guidance unchanged.",
            "US CPI print due in 36 hours (high-impact).",
        ],
    )

    brain = HybridStrategy(threshold=0.10)
    decision = brain.decide(ctx)

    print(f"Symbol        : {ctx.symbol}")
    print(f"Last price    : {ctx.last_price:.5f}")
    print(f"Decision src  : {decision.source}")
    print(f"Target weight : {decision.target_weight:+.3f}")
    print(f"Confidence    : {decision.confidence:.2f}")
    print(f"Rationale     : {decision.rationale}")


if __name__ == "__main__":
    main()
