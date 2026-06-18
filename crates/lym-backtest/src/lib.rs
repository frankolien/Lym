//! `lym-backtest` — a single-instrument, bar-by-bar backtester.
//!
//! It drives a [`Strategy`](lym_strategy::Strategy) over a slice of candles,
//! converts each target-weight [`Decision`](lym_strategy::Decision) into orders
//! sized against current equity, fills them through a
//! [`FillModel`](lym_execution::FillModel), and accounts the result in a
//! [`Portfolio`](lym_core::Portfolio). The output [`BacktestReport`] carries the
//! equity curve, the trade blotter, and summary [`Metrics`].

mod metrics;

pub use metrics::Metrics;

use lym_core::{Candle, Order, Portfolio, Side, Symbol, TimeFrame};
use lym_execution::FillModel;
use lym_strategy::Strategy;
use serde::Serialize;

/// Knobs for a backtest run.
#[derive(Debug, Clone, Copy)]
pub struct BacktestConfig {
    pub initial_cash: f64,
    pub fill_model: FillModel,
    pub timeframe: TimeFrame,
    /// Cap on |target weight| actually taken (defense against a runaway signal).
    pub max_position_weight: f64,
}

impl Default for BacktestConfig {
    fn default() -> Self {
        BacktestConfig {
            initial_cash: 100_000.0,
            fill_model: FillModel::default(),
            timeframe: TimeFrame::H1,
            max_position_weight: 1.0,
        }
    }
}

/// One executed fill, recorded for the blotter.
#[derive(Debug, Clone, Serialize)]
pub struct TradeRecord {
    pub ts: i64,
    pub side: Side,
    pub qty: f64,
    pub price: f64,
    pub fee: f64,
    /// Realized P&L produced by this fill (non-zero only when closing/flipping).
    pub realized: f64,
}

/// Full result of a backtest.
#[derive(Debug, Clone, Serialize)]
pub struct BacktestReport {
    pub strategy: String,
    pub symbol: String,
    pub initial_cash: f64,
    pub final_equity: f64,
    /// `(epoch_seconds, equity)` for every bar.
    pub equity_curve: Vec<(i64, f64)>,
    pub trades: Vec<TradeRecord>,
    pub metrics: Metrics,
}

/// Run a backtest. `candles` must be oldest-first and all the same symbol.
pub fn run(
    mut strategy: Box<dyn Strategy>,
    candles: &[Candle],
    config: BacktestConfig,
) -> BacktestReport {
    let symbol: Symbol = candles
        .first()
        .map(|c| c.symbol.clone())
        .unwrap_or_else(|| Symbol::new("UNKNOWN"));

    let mut portfolio = Portfolio::new(config.initial_cash);
    let mut equity_curve: Vec<(i64, f64)> = Vec::with_capacity(candles.len());
    let mut trades: Vec<TradeRecord> = Vec::new();
    let warmup = strategy.warmup();
    let mut order_id: u64 = 0;

    for (i, candle) in candles.iter().enumerate() {
        let decision = strategy.on_candle(candle);
        let price = candle.close;

        if i >= warmup {
            let equity = portfolio.equity_single(&symbol, price);
            let weight = decision
                .target_weight
                .clamp(-config.max_position_weight, config.max_position_weight);
            let target_qty = if price > 0.0 {
                weight * equity / price
            } else {
                0.0
            };
            let current_qty = portfolio.position(&symbol).qty;
            let delta = target_qty - current_qty;

            // Only trade if the adjustment is economically meaningful.
            if delta.abs() * price > equity * 1e-4 {
                let side = if delta > 0.0 { Side::Buy } else { Side::Sell };
                order_id += 1;
                let order =
                    Order::market(order_id, symbol.clone(), side, delta.abs(), candle.ts);
                let fill = config.fill_model.fill(&order, price);

                let realized_before = portfolio.realized_pnl;
                portfolio.apply_fill(&fill);
                let realized = portfolio.realized_pnl - realized_before;

                trades.push(TradeRecord {
                    ts: candle.ts.timestamp(),
                    side: fill.side,
                    qty: fill.qty,
                    price: fill.price,
                    fee: fill.fee,
                    realized,
                });
            }
        }

        let equity = portfolio.equity_single(&symbol, price);
        equity_curve.push((candle.ts.timestamp(), equity));
    }

    let final_equity = equity_curve.last().map(|(_, e)| *e).unwrap_or(config.initial_cash);
    let metrics = Metrics::compute(&equity_curve, &trades, config.timeframe);

    BacktestReport {
        strategy: strategy.name(),
        symbol: symbol.to_string(),
        initial_cash: config.initial_cash,
        final_equity,
        equity_curve,
        trades,
        metrics,
    }
}
