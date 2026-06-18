//! `lym-data` — market data sources behind one [`MarketDataProvider`] trait.
//!
//! FX (OANDA) and crypto (Binance) are both reached through the same interface,
//! so the rest of the system never knows which venue a candle came from. The
//! [`SyntheticProvider`] lets the CLI run a backtest with zero setup, and
//! [`CsvProvider`] loads your own history.

mod csv;
mod live;
mod synthetic;

pub use csv::CsvProvider;
pub use live::{BinanceProvider, OandaProvider};
pub use synthetic::{synthetic_candles, SyntheticProvider};

use async_trait::async_trait;
use lym_core::{Candle, Result, Symbol, TimeFrame};

/// A source of historical and (optionally) streaming market data.
#[async_trait]
pub trait MarketDataProvider: Send + Sync {
    fn name(&self) -> &str;

    /// Fetch up to `limit` historical candles for `symbol` at `tf`, oldest first.
    async fn history(&self, symbol: &Symbol, tf: TimeFrame, limit: usize) -> Result<Vec<Candle>>;
}
