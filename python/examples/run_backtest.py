"""Demo: drive the Rust backtest core from Python via the bridge.

    cargo build --release        # so the CLI binary exists
    python python/examples/run_backtest.py
"""

from __future__ import annotations

from lym.bridge import run_backtest


def main() -> None:
    report = run_backtest(symbol="EUR_USD", bars=2000, fast=20, slow=50)
    m = report["metrics"]
    print(f"Strategy      : {report['strategy']}")
    print(f"Symbol        : {report['symbol']}")
    print(f"Final equity  : {report['final_equity']:.2f}")
    print(f"Total return  : {m['total_return'] * 100:+.2f}%")
    print(f"Sharpe        : {m['sharpe']:.2f}")
    print(f"Max drawdown  : {m['max_drawdown'] * 100:.2f}%")
    print(f"Trades        : {m['num_trades']}")
    print(f"Win rate      : {m['win_rate'] * 100:.1f}%")


if __name__ == "__main__":
    main()
