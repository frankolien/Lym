"""Bridge to the Rust backtest core.

Prefers the in-process native module (``lym_native``, built with maturin). Falls
back to invoking the ``lym`` CLI binary with ``--json``. Either way you get a
plain dict with the backtest report.
"""

from __future__ import annotations

import json
import subprocess
from pathlib import Path


def _repo_root() -> Path:
    # python/lym/bridge.py -> python/lym -> python -> repo root
    return Path(__file__).resolve().parents[2]


def _find_cli() -> Path | None:
    for profile in ("release", "debug"):
        candidate = _repo_root() / "target" / profile / "lym"
        if candidate.exists():
            return candidate
    return None


def run_backtest(
    symbol: str = "EUR_USD",
    bars: int = 2000,
    fast: int = 20,
    slow: int = 50,
    cash: float = 100_000.0,
    commission_bps: float = 1.0,
    slippage_bps: float = 2.0,
    long_only: bool = False,
    seed: int = 42,
    start_price: float = 1.10,
) -> dict:
    """Run a backtest in the Rust core and return the report as a dict."""
    # 1) Native module (fastest, in-process).
    try:
        import lym_native

        raw = lym_native.run_backtest_json(
            symbol,
            bars=bars,
            fast=fast,
            slow=slow,
            cash=cash,
            commission_bps=commission_bps,
            slippage_bps=slippage_bps,
            long_only=long_only,
            seed=seed,
            start_price=start_price,
        )
        return json.loads(raw)
    except ImportError:
        pass

    # 2) CLI fallback.
    cli = _find_cli()
    if cli is None:
        raise RuntimeError(
            "Neither the `lym_native` module nor the `lym` CLI binary was found. "
            "Build the core with `cargo build --release` (CLI) or "
            "`cd crates/lym-py && maturin develop` (native module)."
        )

    cmd = [
        str(cli),
        "backtest",
        "--symbol", symbol,
        "--bars", str(bars),
        "--fast", str(fast),
        "--slow", str(slow),
        "--cash", str(cash),
        "--commission-bps", str(commission_bps),
        "--slippage-bps", str(slippage_bps),
        "--seed", str(seed),
        "--start-price", str(start_price),
        "--json",
    ]
    if long_only:
        cmd.append("--long-only")

    out = subprocess.run(cmd, capture_output=True, text=True, check=True)
    return json.loads(out.stdout)
