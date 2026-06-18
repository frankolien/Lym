use crate::{Side, Symbol};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A net position in a single instrument, tracked with average-cost accounting.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Position {
    /// Signed quantity: positive = long, negative = short.
    pub qty: f64,
    /// Average entry price of the currently-open quantity.
    pub avg_price: f64,
}

impl Position {
    /// Apply a fill to this position and return the *realized* P&L produced by
    /// any quantity that was closed or flipped.
    pub fn apply(&mut self, side: Side, qty: f64, price: f64) -> f64 {
        let signed = side.sign() * qty;
        let old = self.qty;
        let new = old + signed;
        let mut realized = 0.0;

        let increasing = old == 0.0 || (old > 0.0) == (signed > 0.0);
        if increasing {
            // Opening or adding to the position: roll the average price.
            let total = self.avg_price * old.abs() + price * signed.abs();
            self.avg_price = if new != 0.0 { total / new.abs() } else { 0.0 };
        } else {
            // Reducing, closing, or flipping: realize P&L on the closed amount.
            let closed = signed.abs().min(old.abs());
            let dir = old.signum();
            realized = (price - self.avg_price) * closed * dir;
            if new == 0.0 {
                self.avg_price = 0.0;
            } else if new.signum() != old.signum() {
                // Flipped past flat — the residual opens at the fill price.
                self.avg_price = price;
            }
            // Pure reduction leaves avg_price unchanged.
        }

        self.qty = new;
        realized
    }

    /// Mark-to-market unrealized P&L at `price`.
    pub fn unrealized(&self, price: f64) -> f64 {
        (price - self.avg_price) * self.qty
    }

    pub fn is_flat(&self) -> bool {
        self.qty.abs() < f64::EPSILON
    }
}

/// Account-level state: cash plus open positions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Portfolio {
    pub cash: f64,
    pub positions: HashMap<Symbol, Position>,
    pub realized_pnl: f64,
}

impl Portfolio {
    pub fn new(initial_cash: f64) -> Self {
        Portfolio {
            cash: initial_cash,
            positions: HashMap::new(),
            realized_pnl: 0.0,
        }
    }

    pub fn position(&self, symbol: &Symbol) -> Position {
        self.positions.get(symbol).cloned().unwrap_or_default()
    }

    /// Apply a fill: adjust cash, update the position, and accumulate realized P&L.
    pub fn apply_fill(&mut self, fill: &crate::Fill) {
        self.cash += fill.cash_flow();
        let pos = self.positions.entry(fill.symbol.clone()).or_default();
        let realized = pos.apply(fill.side, fill.qty, fill.price);
        self.realized_pnl += realized;
        if pos.is_flat() {
            self.positions.remove(&fill.symbol);
        }
    }

    /// Total mark-to-market equity given the latest prices.
    pub fn equity(&self, prices: &HashMap<Symbol, f64>) -> f64 {
        let mut eq = self.cash;
        for (sym, pos) in &self.positions {
            if let Some(px) = prices.get(sym) {
                eq += pos.qty * px;
            }
        }
        eq
    }

    /// Convenience for single-instrument backtests.
    pub fn equity_single(&self, symbol: &Symbol, price: f64) -> f64 {
        self.cash + self.position(symbol).qty * price
    }
}
