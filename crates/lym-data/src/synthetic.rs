use crate::MarketDataProvider;
use async_trait::async_trait;
use chrono::{Duration, TimeZone, Utc};
use lym_core::{Candle, Result, Symbol, TimeFrame};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// Generate a geometric-Brownian-motion price path as OHLCV candles. Pure and
/// deterministic given `seed` — used by the CLI so a backtest runs with no data
/// files, and by the PyO3 bridge for reproducible research.
pub fn synthetic_candles(
    symbol: &Symbol,
    tf: TimeFrame,
    n: usize,
    start_price: f64,
    seed: u64,
) -> Vec<Candle> {
    let mut rng = StdRng::seed_from_u64(seed);
    // Per-bar drift and volatility (gentle upward drift, realistic-ish vol).
    let mu = 0.00002_f64;
    let sigma = 0.004_f64;

    let mut price = start_price;
    let mut candles = Vec::with_capacity(n);
    let start = Utc.timestamp_opt(1_600_000_000, 0).single().unwrap();
    let step = Duration::seconds(tf.seconds());

    for i in 0..n {
        let z = standard_normal(&mut rng);
        let ret = mu + sigma * z;
        let open = price;
        let close = (open * (1.0 + ret)).max(1e-9);
        // Intrabar wiggle for high/low.
        let wig = sigma * 0.5 * start_price.max(open);
        let high = open.max(close) + rng.gen::<f64>() * wig;
        let low = (open.min(close) - rng.gen::<f64>() * wig).max(1e-9);
        let volume = 1_000.0 + rng.gen::<f64>() * 1_000.0;

        candles.push(Candle {
            symbol: symbol.clone(),
            ts: start + step * (i as i32),
            open,
            high,
            low,
            close,
            volume,
        });
        price = close;
    }
    candles
}

/// Box–Muller transform for a standard normal sample (avoids a `rand_distr` dep).
fn standard_normal(rng: &mut StdRng) -> f64 {
    let u1: f64 = rng.gen::<f64>().max(1e-12);
    let u2: f64 = rng.gen::<f64>();
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

/// A [`MarketDataProvider`] that serves a synthetic random walk.
pub struct SyntheticProvider {
    start_price: f64,
    seed: u64,
}

impl SyntheticProvider {
    pub fn new(start_price: f64, seed: u64) -> Self {
        SyntheticProvider { start_price, seed }
    }
}

impl Default for SyntheticProvider {
    fn default() -> Self {
        SyntheticProvider::new(1.10, 42)
    }
}

#[async_trait]
impl MarketDataProvider for SyntheticProvider {
    fn name(&self) -> &str {
        "synthetic"
    }

    async fn history(&self, symbol: &Symbol, tf: TimeFrame, limit: usize) -> Result<Vec<Candle>> {
        Ok(synthetic_candles(
            symbol,
            tf,
            limit,
            self.start_price,
            self.seed,
        ))
    }
}
