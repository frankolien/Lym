//! Live venue adapters backed by REST.
//!
//! Both implement the same [`MarketDataProvider`] trait as the synthetic/CSV
//! providers, so nothing downstream knows or cares which venue a candle came
//! from. Binance public klines need no credentials; OANDA needs a (free)
//! practice-account token.

use crate::MarketDataProvider;
use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use lym_core::{Candle, LymError, Result, Symbol, TimeFrame};
use serde::Deserialize;

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("lym/0.1")
        .build()
        .expect("failed to build HTTP client")
}

fn data_err(provider: &str, e: impl std::fmt::Display) -> LymError {
    LymError::Data(format!("{provider}: {e}"))
}

// ---------------------------------------------------------------------------
// OANDA v20 (FX)
// ---------------------------------------------------------------------------

/// OANDA v20 REST adapter (FX). Uses mid prices.
pub struct OandaProvider {
    pub token: String,
    pub account_id: String,
    pub practice: bool,
}

impl OandaProvider {
    pub fn new(token: impl Into<String>, account_id: impl Into<String>, practice: bool) -> Self {
        OandaProvider {
            token: token.into(),
            account_id: account_id.into(),
            practice,
        }
    }

    pub fn host(&self) -> &'static str {
        if self.practice {
            "https://api-fxpractice.oanda.com"
        } else {
            "https://api-fxtrade.oanda.com"
        }
    }

    pub fn granularity(tf: TimeFrame) -> &'static str {
        match tf {
            TimeFrame::M1 => "M1",
            TimeFrame::M5 => "M5",
            TimeFrame::M15 => "M15",
            TimeFrame::H1 => "H1",
            TimeFrame::H4 => "H4",
            TimeFrame::D1 => "D",
        }
    }
}

#[derive(Debug, Deserialize)]
struct OandaCandlesResp {
    candles: Vec<OandaCandle>,
}

#[derive(Debug, Deserialize)]
struct OandaCandle {
    time: String,
    volume: f64,
    mid: OandaMid,
    #[serde(default)]
    complete: bool,
}

#[derive(Debug, Deserialize)]
struct OandaMid {
    o: String,
    h: String,
    l: String,
    c: String,
}

#[async_trait]
impl MarketDataProvider for OandaProvider {
    fn name(&self) -> &str {
        "oanda"
    }

    async fn history(&self, symbol: &Symbol, tf: TimeFrame, limit: usize) -> Result<Vec<Candle>> {
        if self.token.is_empty() {
            return Err(LymError::Config(
                "OANDA_API_TOKEN is not set (create a free fxTrade Practice account)".into(),
            ));
        }
        let count = limit.clamp(1, 5000);
        let url = format!(
            "{}/v3/instruments/{}/candles?granularity={}&count={}&price=M",
            self.host(),
            symbol,
            Self::granularity(tf),
            count
        );

        let resp = http_client()
            .get(&url)
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|e| data_err("oanda", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(data_err("oanda", format!("HTTP {status}: {body}")));
        }

        let parsed: OandaCandlesResp = resp.json().await.map_err(|e| data_err("oanda", e))?;
        let mut out = Vec::with_capacity(parsed.candles.len());
        for c in parsed.candles {
            if !c.complete {
                continue; // skip the still-forming candle
            }
            let ts = DateTime::parse_from_rfc3339(&c.time)
                .map_err(|e| data_err("oanda", format!("bad time {}: {e}", c.time)))?
                .with_timezone(&Utc);
            let f = |s: &str, field: &str| -> Result<f64> {
                s.parse::<f64>()
                    .map_err(|e| data_err("oanda", format!("bad {field}: {e}")))
            };
            out.push(Candle {
                symbol: symbol.clone(),
                ts,
                open: f(&c.mid.o, "open")?,
                high: f(&c.mid.h, "high")?,
                low: f(&c.mid.l, "low")?,
                close: f(&c.mid.c, "close")?,
                volume: c.volume,
            });
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// Binance Spot (crypto)
// ---------------------------------------------------------------------------

/// Binance Spot REST adapter (crypto). Public klines need no key.
pub struct BinanceProvider {
    pub api_key: String,
    pub api_secret: String,
    pub testnet: bool,
}

impl BinanceProvider {
    pub fn new(api_key: impl Into<String>, api_secret: impl Into<String>, testnet: bool) -> Self {
        BinanceProvider {
            api_key: api_key.into(),
            api_secret: api_secret.into(),
            testnet,
        }
    }

    pub fn host(&self) -> &'static str {
        if self.testnet {
            "https://testnet.binance.vision"
        } else {
            "https://api.binance.com"
        }
    }

    pub fn interval(tf: TimeFrame) -> &'static str {
        match tf {
            TimeFrame::M1 => "1m",
            TimeFrame::M5 => "5m",
            TimeFrame::M15 => "15m",
            TimeFrame::H1 => "1h",
            TimeFrame::H4 => "4h",
            TimeFrame::D1 => "1d",
        }
    }
}

/// A Binance kline is a heterogeneous JSON array; serde maps it to this tuple:
/// `[openTime, open, high, low, close, volume, closeTime, quoteVol, trades,
///   takerBase, takerQuote, ignore]`.
type BinanceKline = (
    i64,    // open time (ms)
    String, // open
    String, // high
    String, // low
    String, // close
    String, // volume
    i64,    // close time (ms)
    String, // quote asset volume
    i64,    // number of trades
    String, // taker buy base
    String, // taker buy quote
    String, // ignore
);

#[async_trait]
impl MarketDataProvider for BinanceProvider {
    fn name(&self) -> &str {
        "binance"
    }

    async fn history(&self, symbol: &Symbol, tf: TimeFrame, limit: usize) -> Result<Vec<Candle>> {
        let count = limit.clamp(1, 1000);
        let url = format!(
            "{}/api/v3/klines?symbol={}&interval={}&limit={}",
            self.host(),
            symbol,
            Self::interval(tf),
            count
        );

        let resp = http_client()
            .get(&url)
            .send()
            .await
            .map_err(|e| data_err("binance", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(data_err("binance", format!("HTTP {status}: {body}")));
        }

        let rows: Vec<BinanceKline> = resp.json().await.map_err(|e| data_err("binance", e))?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let ts = Utc
                .timestamp_millis_opt(r.0)
                .single()
                .ok_or_else(|| data_err("binance", "bad timestamp"))?;
            let f = |s: &str, field: &str| -> Result<f64> {
                s.parse::<f64>()
                    .map_err(|e| data_err("binance", format!("bad {field}: {e}")))
            };
            out.push(Candle {
                symbol: symbol.clone(),
                ts,
                open: f(&r.1, "open")?,
                high: f(&r.2, "high")?,
                low: f(&r.3, "low")?,
                close: f(&r.4, "close")?,
                volume: f(&r.5, "volume")?,
            });
        }
        Ok(out)
    }
}
