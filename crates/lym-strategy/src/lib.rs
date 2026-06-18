//! `lym-strategy` — the signal-generation layer.
//!
//! A [`Strategy`] consumes candles and emits a [`Decision`]: a *target weight*
//! in `[-1.0, 1.0]` expressing desired signed exposure as a fraction of equity.
//! `+1.0` = fully long, `-1.0` = fully short, `0.0` = flat. The backtester and
//! live engine translate the target weight into orders by sizing against
//! current equity — so the same strategy drives backtests and live trading.
//!
//! This "target weight" contract is also exactly what the Python hybrid layer
//! produces: quant signals propose a weight, the Claude reasoning agent revises
//! it, and the final number flows back through the same path.

pub mod indicators;
pub mod ma_crossover;

pub use ma_crossover::MaCrossover;

use lym_core::Candle;

/// A strategy's view at a single bar.
#[derive(Debug, Clone)]
pub struct Decision {
    /// Desired signed exposure as a fraction of equity, clamped to [-1, 1].
    pub target_weight: f64,
    /// Optional confidence in [0, 1] — used by the hybrid sizer / risk layer.
    pub confidence: f64,
    /// Human-readable rationale (handy for the LLM layer and for logs).
    pub reason: String,
}

impl Decision {
    pub fn flat(reason: impl Into<String>) -> Self {
        Decision {
            target_weight: 0.0,
            confidence: 0.0,
            reason: reason.into(),
        }
    }

    pub fn new(target_weight: f64, confidence: f64, reason: impl Into<String>) -> Self {
        Decision {
            target_weight: target_weight.clamp(-1.0, 1.0),
            confidence: confidence.clamp(0.0, 1.0),
            reason: reason.into(),
        }
    }
}

/// A trading strategy. One instance drives one instrument's bar stream.
pub trait Strategy: Send {
    /// Stable identifier, e.g. `"ma_crossover(20/50)"`.
    fn name(&self) -> String;

    /// Number of leading bars to feed before decisions are meaningful. The
    /// backtester withholds trading until this many bars have been seen.
    fn warmup(&self) -> usize;

    /// Process the next candle and emit a target-weight decision.
    fn on_candle(&mut self, candle: &Candle) -> Decision;
}
