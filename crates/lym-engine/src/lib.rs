//! `lym-engine` — orchestration for live and paper trading.
//!
//! The [`TradingEngine`] wires together a strategy, a [`Broker`], and a
//! [`RiskManager`], then steps through a candle stream the way a live loop
//! would: push the price to the broker, ask the strategy for a target weight,
//! size it against equity, submit an order, and account the fill. Because it
//! drives the async [`Broker`] trait, the same engine runs against the
//! [`PaperBroker`](lym_execution::PaperBroker) today and a real venue once the
//! live adapters are implemented.

mod risk;

pub use risk::RiskManager;

use lym_core::{Candle, Order, Portfolio, Side, Symbol};
use lym_execution::Broker;
use lym_strategy::Strategy;
use std::sync::Arc;
use tracing::{info, warn};

#[derive(Debug, Clone, Copy)]
pub struct EngineConfig {
    pub initial_cash: f64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            initial_cash: 100_000.0,
        }
    }
}

/// Outcome of an engine run.
#[derive(Debug, Clone)]
pub struct EngineSummary {
    pub final_equity: f64,
    pub realized_pnl: f64,
    pub fills: usize,
    pub halted: bool,
}

pub struct TradingEngine {
    symbol: Symbol,
    strategy: Box<dyn Strategy>,
    broker: Arc<dyn Broker>,
    risk: RiskManager,
    portfolio: Portfolio,
    order_id: u64,
}

impl TradingEngine {
    pub fn new(
        symbol: Symbol,
        strategy: Box<dyn Strategy>,
        broker: Arc<dyn Broker>,
        risk: RiskManager,
        config: EngineConfig,
    ) -> Self {
        TradingEngine {
            symbol,
            strategy,
            broker,
            risk,
            portfolio: Portfolio::new(config.initial_cash),
            order_id: 0,
        }
    }

    /// Drive the engine across a sequence of candles, as a live loop would. In
    /// production this becomes a subscription to streaming bars/ticks.
    pub async fn run(&mut self, candles: &[Candle]) -> EngineSummary {
        let warmup = self.strategy.warmup();
        let mut fills = 0usize;

        for (i, candle) in candles.iter().enumerate() {
            let price = candle.close;
            self.broker.on_price(&self.symbol, price).await;

            let decision = self.strategy.on_candle(candle);
            let equity = self.portfolio.equity_single(&self.symbol, price);

            // Risk: drawdown kill-switch. Once halted, we stop opening exposure.
            if self.risk.observe_equity(equity) {
                warn!(equity, "drawdown kill-switch tripped — halting new exposure");
                break;
            }

            if i < warmup {
                continue;
            }

            let weight = self.risk.sized_weight(decision.target_weight);
            let target_qty = if price > 0.0 { weight * equity / price } else { 0.0 };
            let current_qty = self.portfolio.position(&self.symbol).qty;
            let delta = target_qty - current_qty;

            if delta.abs() * price <= equity * 1e-4 {
                continue;
            }

            let side = if delta > 0.0 { Side::Buy } else { Side::Sell };
            self.order_id += 1;
            let order = Order::market(self.order_id, self.symbol.clone(), side, delta.abs(), candle.ts);

            match self.broker.submit(order).await {
                Ok(fill) => {
                    self.portfolio.apply_fill(&fill);
                    fills += 1;
                    info!(
                        ts = %candle.ts,
                        side = ?fill.side,
                        qty = fill.qty,
                        price = fill.price,
                        weight,
                        reason = %decision.reason,
                        "fill"
                    );
                }
                Err(e) => warn!(error = %e, "order rejected"),
            }
        }

        let last_price = candles.last().map(|c| c.close).unwrap_or(0.0);
        EngineSummary {
            final_equity: self.portfolio.equity_single(&self.symbol, last_price),
            realized_pnl: self.portfolio.realized_pnl,
            fills,
            halted: self.risk.is_halted(),
        }
    }
}
