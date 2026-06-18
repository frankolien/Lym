use crate::MarketDataProvider;
use async_trait::async_trait;
use chrono::{TimeZone, Utc};
use lym_core::{Candle, LymError, Result, Symbol, TimeFrame};
use std::path::PathBuf;

/// Loads candles from a CSV file with a header row:
/// `timestamp,open,high,low,close,volume`, where `timestamp` is either a Unix
/// epoch (seconds) or an RFC 3339 datetime.
pub struct CsvProvider {
    path: PathBuf,
}

impl CsvProvider {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        CsvProvider { path: path.into() }
    }

    fn parse(&self, symbol: &Symbol) -> Result<Vec<Candle>> {
        let text = std::fs::read_to_string(&self.path)
            .map_err(|e| LymError::Data(format!("reading {}: {e}", self.path.display())))?;

        let mut candles = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            // Skip a header row if present.
            if i == 0 && line.to_ascii_lowercase().starts_with("timestamp") {
                continue;
            }
            let cols: Vec<&str> = line.split(',').map(|c| c.trim()).collect();
            if cols.len() < 6 {
                return Err(LymError::Data(format!(
                    "line {}: expected 6 columns, got {}",
                    i + 1,
                    cols.len()
                )));
            }
            let ts = parse_ts(cols[0])
                .ok_or_else(|| LymError::Data(format!("line {}: bad timestamp", i + 1)))?;
            let f = |idx: usize| -> Result<f64> {
                cols[idx]
                    .parse::<f64>()
                    .map_err(|e| LymError::Data(format!("line {}: col {idx}: {e}", i + 1)))
            };
            candles.push(Candle {
                symbol: symbol.clone(),
                ts,
                open: f(1)?,
                high: f(2)?,
                low: f(3)?,
                close: f(4)?,
                volume: f(5)?,
            });
        }
        if candles.is_empty() {
            return Err(LymError::Data("no candles parsed from CSV".into()));
        }
        Ok(candles)
    }
}

fn parse_ts(s: &str) -> Option<chrono::DateTime<Utc>> {
    if let Ok(epoch) = s.parse::<i64>() {
        return Utc.timestamp_opt(epoch, 0).single();
    }
    chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

#[async_trait]
impl MarketDataProvider for CsvProvider {
    fn name(&self) -> &str {
        "csv"
    }

    async fn history(&self, symbol: &Symbol, _tf: TimeFrame, limit: usize) -> Result<Vec<Candle>> {
        let mut candles = self.parse(symbol)?;
        if candles.len() > limit {
            candles.drain(0..candles.len() - limit);
        }
        Ok(candles)
    }
}
