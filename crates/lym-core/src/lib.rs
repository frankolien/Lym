//! `lym-core` — the market-agnostic domain model shared by every other crate.
//!
//! Prices and quantities are `f64`. This is a deliberate simplification for a
//! research/backtesting skeleton (it keeps return/Sharpe/drawdown math clean).
//! A production execution path that touches real money should move money fields
//! to a fixed-point type such as `rust_decimal`.

mod error;
mod market;
mod order;
mod portfolio;

pub use error::{LymError, Result};
pub use market::{Candle, Tick};
pub use order::{Fill, Order, OrderType, Side};
pub use portfolio::{Portfolio, Position};

use serde::{Deserialize, Serialize};
use std::fmt;

/// A tradeable instrument identifier, e.g. `EUR_USD` or `BTCUSDT`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Symbol(pub String);

impl Symbol {
    pub fn new(s: impl Into<String>) -> Self {
        Symbol(s.into())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for Symbol {
    fn from(s: &str) -> Self {
        Symbol(s.to_string())
    }
}

/// Broad asset class. The engine treats all of these through the same
/// `MarketDataProvider` / `Broker` interfaces; this only affects metadata
/// (lot sizes, pip conventions, trading calendar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetClass {
    Fx,
    Crypto,
    Equity,
}

/// Candle/bar resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimeFrame {
    M1,
    M5,
    M15,
    H1,
    H4,
    D1,
}

impl TimeFrame {
    /// Approximate number of bars of this timeframe in a calendar year — used
    /// to annualize returns and Sharpe ratios in the backtester.
    pub fn bars_per_year(self) -> f64 {
        match self {
            TimeFrame::M1 => 525_600.0,
            TimeFrame::M5 => 105_120.0,
            TimeFrame::M15 => 35_040.0,
            TimeFrame::H1 => 8_760.0,
            TimeFrame::H4 => 2_190.0,
            TimeFrame::D1 => 365.0,
        }
    }

    pub fn seconds(self) -> i64 {
        match self {
            TimeFrame::M1 => 60,
            TimeFrame::M5 => 300,
            TimeFrame::M15 => 900,
            TimeFrame::H1 => 3_600,
            TimeFrame::H4 => 14_400,
            TimeFrame::D1 => 86_400,
        }
    }
}

/// Static metadata about an instrument.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instrument {
    pub symbol: Symbol,
    pub asset_class: AssetClass,
    /// Smallest price increment that matters for this instrument (a "pip" for
    /// FX, a tick for crypto/equities). Informational for the skeleton.
    pub pip: f64,
}

impl Instrument {
    pub fn fx(symbol: impl Into<String>) -> Self {
        Instrument {
            symbol: Symbol::new(symbol),
            asset_class: AssetClass::Fx,
            pip: 0.0001,
        }
    }

    pub fn crypto(symbol: impl Into<String>) -> Self {
        Instrument {
            symbol: Symbol::new(symbol),
            asset_class: AssetClass::Crypto,
            pip: 0.01,
        }
    }
}
