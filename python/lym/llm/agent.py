"""Claude-powered reasoning agent.

The quant layer says *whether* and *which way* to lean; this agent decides *how
much*, taking the quant signal, recent price action, and any news into account.
It returns a structured, validated decision via Claude's structured outputs.

Model & API choices follow Anthropic's current guidance:
- model ``claude-opus-4-8`` (most capable Opus-tier),
- adaptive thinking (``thinking={"type": "adaptive"}``),
- structured outputs via ``client.messages.parse(output_format=...)``.
"""

from __future__ import annotations

import os
from typing import Literal

from pydantic import BaseModel, Field

from ..types import MarketContext, QuantSignal

MODEL = "claude-opus-4-8"

SYSTEM_PROMPT = """\
You are a disciplined, risk-aware trading analyst for FX and crypto markets.
You are given a deterministic quant signal plus recent market context, and you
decide the final position as a target weight: signed exposure as a fraction of
account equity, where +1.0 is fully long, -1.0 is fully short, and 0.0 is flat.

Principles:
- The quant signal is your prior, not an order. Respect it, but down-size into
  noise, conflicting signals, or thin conviction.
- Size to conviction. A weak or mixed setup deserves a small weight (e.g. 0.1-0.3),
  not a full position.
- Treat news as a risk modifier: imminent high-impact events warrant smaller size.
- Never exceed [-1.0, 1.0]. When uncertain, prefer a smaller absolute weight.
- Be concise and concrete in your rationale (one or two sentences).
"""


class TradeDecision(BaseModel):
    """Structured output schema the model must conform to."""

    action: Literal["long", "short", "flat"] = Field(
        description="Directional stance for the position."
    )
    target_weight: float = Field(
        ge=-1.0, le=1.0, description="Signed exposure as a fraction of equity, in [-1, 1]."
    )
    confidence: float = Field(ge=0.0, le=1.0, description="Conviction in [0, 1].")
    rationale: str = Field(description="One or two sentences explaining the decision.")


class ReasoningAgent:
    """Wraps the Anthropic client for trade reasoning."""

    def __init__(self, model: str = MODEL):
        self.model = model
        self._client = None

    @staticmethod
    def available() -> bool:
        """True if the SDK is importable and an API key is configured."""
        if not os.environ.get("ANTHROPIC_API_KEY"):
            return False
        try:
            import anthropic  # noqa: F401
        except ImportError:
            return False
        return True

    def _client_lazy(self):
        if self._client is None:
            import anthropic

            self._client = anthropic.Anthropic()
        return self._client

    def evaluate(self, ctx: MarketContext, quant: QuantSignal) -> TradeDecision:
        """Ask Claude to turn the quant prior + context into a sized decision."""
        client = self._client_lazy()
        prompt = self._build_prompt(ctx, quant)

        response = client.messages.parse(
            model=self.model,
            max_tokens=2000,
            thinking={"type": "adaptive"},
            system=SYSTEM_PROMPT,
            messages=[{"role": "user", "content": prompt}],
            output_format=TradeDecision,
        )
        decision = response.parsed_output
        if decision is None:
            # Safety net: a refusal or non-conforming output.
            return TradeDecision(
                action="flat",
                target_weight=0.0,
                confidence=0.0,
                rationale="Model returned no structured decision; staying flat.",
            )
        return decision

    @staticmethod
    def _build_prompt(ctx: MarketContext, quant: QuantSignal) -> str:
        closes = ctx.closes
        last = closes[-1]
        ret_20 = (last / closes[-21] - 1.0) * 100 if len(closes) > 21 else 0.0
        recent = ", ".join(f"{c:.5f}" for c in closes[-10:])
        comps = ", ".join(f"{k}={v:+.2f}" for k, v in quant.components.items())
        news = "\n".join(f"- {h}" for h in ctx.news) if ctx.news else "(none provided)"

        return f"""\
Instrument: {ctx.symbol} ({ctx.asset_class})
Last price: {last:.5f}
Trailing 20-bar return: {ret_20:+.2f}%
Recent closes (last 10, oldest->newest): {recent}

Quant signal (net, in [-1,1]): {quant.value:+.3f}
Quant confidence: {quant.confidence:.2f}
Signal components: {comps}

Recent news / catalysts:
{news}

Decide the final target weight for this instrument now."""
