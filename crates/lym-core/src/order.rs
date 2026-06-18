use crate::Symbol;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    /// +1.0 for a buy, -1.0 for a sell.
    pub fn sign(self) -> f64 {
        match self {
            Side::Buy => 1.0,
            Side::Sell => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "price")]
pub enum OrderType {
    Market,
    Limit(f64),
}

/// An order request from a strategy/engine to a broker.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: u64,
    pub symbol: Symbol,
    pub side: Side,
    /// Quantity in instrument units (always positive; direction is `side`).
    pub qty: f64,
    pub order_type: OrderType,
    #[serde(with = "chrono::serde::ts_seconds")]
    pub ts: DateTime<Utc>,
}

impl Order {
    pub fn market(id: u64, symbol: Symbol, side: Side, qty: f64, ts: DateTime<Utc>) -> Self {
        Order {
            id,
            symbol,
            side,
            qty,
            order_type: OrderType::Market,
            ts,
        }
    }
}

/// A confirmed execution against an `Order`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fill {
    pub order_id: u64,
    pub symbol: Symbol,
    pub side: Side,
    pub qty: f64,
    pub price: f64,
    pub fee: f64,
    #[serde(with = "chrono::serde::ts_seconds")]
    pub ts: DateTime<Utc>,
}

impl Fill {
    /// Signed cash impact of this fill (negative when buying, positive when
    /// selling), inclusive of fees. `cash += fill.cash_flow()`.
    pub fn cash_flow(&self) -> f64 {
        -self.side.sign() * self.qty * self.price - self.fee
    }
}
