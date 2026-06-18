//! `lym-execution` — turning orders into fills.
//!
//! [`FillModel`] is the deterministic core used by the backtester: given a
//! reference price it applies slippage and commission and returns a [`Fill`].
//! The async [`Broker`] trait is the live-trading seam — [`PaperBroker`]
//! implements it by filling at the last seen price (so you can run the engine
//! end-to-end against simulated execution), and the OANDA/Binance live brokers
//! plug in behind the same trait.

mod paper;

pub use paper::PaperBroker;

use async_trait::async_trait;
use lym_core::{Fill, Order, Result, Symbol};

/// How simulated fills are priced. Slippage is always adverse to the order side.
#[derive(Debug, Clone, Copy)]
pub struct FillModel {
    pub commission_bps: f64,
    pub slippage_bps: f64,
}

impl Default for FillModel {
    fn default() -> Self {
        FillModel {
            commission_bps: 1.0,
            slippage_bps: 2.0,
        }
    }
}

impl FillModel {
    pub fn new(commission_bps: f64, slippage_bps: f64) -> Self {
        FillModel {
            commission_bps,
            slippage_bps,
        }
    }

    /// Fill `order` against `ref_price` (typically the bar close or last trade).
    pub fn fill(&self, order: &Order, ref_price: f64) -> Fill {
        let slip = self.slippage_bps / 10_000.0;
        // Buyers pay up, sellers receive less.
        let price = ref_price * (1.0 + order.side.sign() * slip);
        let fee = (self.commission_bps / 10_000.0) * order.qty * price;
        Fill {
            order_id: order.id,
            symbol: order.symbol.clone(),
            side: order.side,
            qty: order.qty,
            price,
            fee,
            ts: order.ts,
        }
    }
}

/// Live execution seam. Implemented by paper and (future) real brokers.
#[async_trait]
pub trait Broker: Send + Sync {
    fn name(&self) -> &str;

    /// Inform the broker of the latest price for an instrument (paper brokers
    /// use this as the fill reference; real brokers may ignore it).
    async fn on_price(&self, symbol: &Symbol, price: f64);

    /// Submit an order and await its fill.
    async fn submit(&self, order: Order) -> Result<Fill>;
}
