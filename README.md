# Lym

An AI trading agent for **FX and crypto**, built as a **Rust core + Python research layer**.

- **Rust** owns the hot path: market-agnostic domain model, event-driven
  backtester, paper broker, live engine loop, and a CLI.
- **Python** owns research and judgement: quant signals + a **Claude**-powered
  reasoning agent, combined into one *hybrid brain*.
- **FX (OANDA)** and **crypto (Binance)** sit behind a single
  `MarketDataProvider` / `Broker` interface, so the engine never cares which
  venue a price came from.

> ⚠️ **Paper-trading / research only.** Nothing here is wired to live money, and
> the example strategy is a baseline (it deliberately loses on a random walk).
> Prove an edge in backtests and paper trading before risking capital.

---

## Architecture

```
                ┌──────────────────────── Python (research / judgement) ─────────────────────┐
                │  lym.signals (momentum, mean-reversion)  ──►  lym.hybrid  ◄── lym.llm       │
                │                                                  │         (Claude agent)    │
                └──────────────────────────────────────────────────┼─────────────────────────┘
                                              target weight  ▼      │ lym.bridge (JSON / PyO3)
┌──────────────────────────────── Rust (execution / data) ─────────┼─────────────────────────┐
│  lym-core      domain types: Symbol, Candle, Order, Fill, Portfolio, Position               │
│  lym-data      MarketDataProvider:  Synthetic │ Csv │ Oanda(stub) │ Binance(stub)           │
│  lym-strategy  Strategy trait + indicators (SMA/EMA/RSI/ATR) + MaCrossover                  │
│  lym-execution Broker trait + FillModel + PaperBroker                                       │
│  lym-backtest  event-driven engine ──► BacktestReport (equity curve, blotter, metrics)      │
│  lym-engine    TradingEngine + RiskManager (drawdown kill-switch)                           │
│  lym-cli       `lym` binary: backtest │ paper │ data                                        │
│  lym-py        PyO3 bindings (`lym_native`)                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────┘
```

The contract between the two halves is one number: a **target weight** in
`[-1, 1]` (signed exposure as a fraction of equity). Quant signals propose it,
the LLM agent revises it, and the Rust engine sizes orders against equity to
hit it — the same path for backtest, paper, and (eventually) live.

## Quickstart

### Rust core

```bash
cargo build --release

# Backtest the MA-crossover on synthetic data (no setup required):
./target/release/lym backtest --symbol EUR_USD --bars 2000 --fast 20 --slow 50

# Paper-trade through the async engine + PaperBroker:
./target/release/lym paper --symbol BTCUSDT --bars 1000 --max-dd 0.20

# Generate a synthetic CSV you can re-load with --csv:
./target/release/lym data sample --symbol EUR_USD --bars 1000 --out data/eurusd.csv
./target/release/lym backtest --csv data/eurusd.csv
```

### Real market data

Binance public klines need no key; OANDA needs a free practice token.

```bash
# Crypto — real BTCUSDT candles straight from Binance (no key required):
./target/release/lym data fetch --provider binance --symbol BTCUSDT --tf h1 --bars 500 --out data/btc.csv
./target/release/lym backtest --csv data/btc.csv --symbol BTCUSDT --fast 12 --slow 26

# FX — OANDA practice account (set OANDA_API_TOKEN in your env / .env):
export OANDA_API_TOKEN=...                 # OANDA_ENV=practice (default) | live
./target/release/lym data fetch --provider oanda --symbol EUR_USD --tf h1 --bars 500 --out data/eurusd.csv
./target/release/lym backtest --csv data/eurusd.csv --symbol EUR_USD
```

> In-sample backtests on a trending segment will look great — that's overfitting,
> not edge. Use out-of-sample data and walk-forward testing before believing any
> number.

### Python research layer

```bash
python3 -m venv .venv && source .venv/bin/activate
pip install -e python            # numpy, pandas, pydantic, anthropic

# Hybrid brain (runs quant-only without a key):
PYTHONPATH=python python python/examples/run_hybrid.py

# Engage the Claude reasoning agent for sizing:
export ANTHROPIC_API_KEY=sk-ant-...
PYTHONPATH=python python python/examples/run_hybrid.py

# Drive the Rust backtester from Python:
PYTHONPATH=python python python/examples/run_backtest.py
```

### Python ↔ Rust native bridge (optional, fastest)

```bash
pip install maturin
cd crates/lym-py && maturin develop      # builds the `lym_native` module
# On Python 3.13+ you may need: PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 maturin develop
```

`lym.bridge.run_backtest(...)` uses `lym_native` if present and falls back to the
`lym` CLI binary otherwise — so it works either way.

## The hybrid brain

| Layer | Role | Speed |
|-------|------|-------|
| `lym.signals` | Momentum + mean-reversion → net signal in `[-1, 1]` | fast, deterministic |
| `lym.hybrid`  | Gate on signal strength; route to LLM or quant-only | — |
| `lym.llm` (Claude `claude-opus-4-8`, adaptive thinking, structured output) | Turn the quant prior + context + news into a *sized* decision | slow, paid |

Cheap quant signals filter first; the LLM is only consulted when a signal clears
the threshold — keeping cost and latency down.

## Going live (where to plug in)

The seams are already cut:

1. **Real data** — ✅ done. `OandaProvider` / `BinanceProvider` in
   [`crates/lym-data/src/live.rs`](crates/lym-data/src/live.rs) fetch real REST
   candles. Next: add streaming (`subscribe()`) for tick-by-tick.
2. **Real execution** — implement the async `Broker` trait for a live venue
   (mirror [`PaperBroker`](crates/lym-execution/src/paper.rs)). This is the only
   place that ever touches real money — keep paper-only until an edge is proven.
3. **Config & secrets** — copy `.env.example` → `.env`; see `config/config.toml`.

## Layout

```
crates/        Rust workspace (lym-core, -data, -strategy, -execution, -backtest, -engine, -cli, -py)
python/lym/    signals/ · llm/ · hybrid.py · bridge.py · types.py
python/examples/  run_hybrid.py · run_backtest.py
config/        config.toml
.env.example   API keys for Anthropic / OANDA / Binance
```
