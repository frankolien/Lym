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
