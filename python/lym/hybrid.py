"""The hybrid brain: quant signals filter, the LLM agent sizes.

Flow:
1. Compute the deterministic quant signal.
2. If |signal| is below ``threshold``, stay flat — no LLM call, no cost.
3. Otherwise, if the Claude agent is available, let it set the final weight
   (with the quant signal and context as its prior).
4. If the agent is unavailable (no key / SDK), fall back to a quant-only weight
   so the system still runs end-to-end.
"""

from __future__ import annotations

from .llm.agent import ReasoningAgent
from .signals import combine
from .types import Decision, MarketContext


class HybridStrategy:
    def __init__(
        self,
        threshold: float = 0.15,
        use_llm: bool = True,
        agent: ReasoningAgent | None = None,
        mom_lookback: int = 20,
        mr_window: int = 20,
    ):
        self.threshold = threshold
        self.use_llm = use_llm
        self.agent = agent or ReasoningAgent()
        self.mom_lookback = mom_lookback
        self.mr_window = mr_window

    def decide(self, ctx: MarketContext) -> Decision:
        quant = combine(ctx.closes, self.mom_lookback, self.mr_window)

        # Step 2: cheap quant gate.
        if abs(quant.value) < self.threshold:
            return Decision(
                target_weight=0.0,
                confidence=quant.confidence,
                rationale=f"Quant signal {quant.value:+.2f} below threshold {self.threshold}.",
                source="quant",
            ).clamped()

        # Step 3: LLM sizing when available.
        if self.use_llm and self.agent.available():
            td = self.agent.evaluate(ctx, quant)
            return Decision(
                target_weight=td.target_weight,
                confidence=td.confidence,
                rationale=f"[LLM] {td.rationale}",
                source="hybrid",
            ).clamped()

        # Step 4: quant-only fallback.
        comps = ", ".join(f"{k}={v:+.2f}" for k, v in quant.components.items())
        return Decision(
            target_weight=quant.value,
            confidence=quant.confidence,
            rationale=f"[quant-only] net={quant.value:+.2f} ({comps})",
            source="quant",
        ).clamped()
