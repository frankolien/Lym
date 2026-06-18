use crate::TradeRecord;
use lym_core::TimeFrame;
use serde::Serialize;
use std::fmt;

/// Summary performance statistics derived from an equity curve and blotter.
#[derive(Debug, Clone, Serialize)]
pub struct Metrics {
    pub total_return: f64,
    pub annualized_return: f64,
    pub annualized_volatility: f64,
    pub sharpe: f64,
    pub max_drawdown: f64,
    pub num_trades: usize,
    pub win_rate: f64,
    pub profit_factor: f64,
}

impl Metrics {
    pub fn compute(equity_curve: &[(i64, f64)], trades: &[TradeRecord], tf: TimeFrame) -> Metrics {
        let n = equity_curve.len();
        if n < 2 {
            return Metrics::empty();
        }

        let first = equity_curve[0].1;
        let last = equity_curve[n - 1].1;
        let total_return = if first != 0.0 { last / first - 1.0 } else { 0.0 };

        // Per-bar simple returns.
        let mut rets: Vec<f64> = Vec::with_capacity(n - 1);
        for w in equity_curve.windows(2) {
            let prev = w[0].1;
            let cur = w[1].1;
            if prev != 0.0 {
                rets.push(cur / prev - 1.0);
            }
        }

        let mean = rets.iter().sum::<f64>() / rets.len().max(1) as f64;
        let var = if rets.len() > 1 {
            rets.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (rets.len() - 1) as f64
        } else {
            0.0
        };
        let std = var.sqrt();
        let bars_per_year = tf.bars_per_year();

        let annualized_return = mean * bars_per_year;
        let annualized_volatility = std * bars_per_year.sqrt();
        let sharpe = if std > 0.0 {
            mean / std * bars_per_year.sqrt()
        } else {
            0.0
        };

        // Max drawdown on the equity curve.
        let mut peak = f64::MIN;
        let mut max_dd = 0.0;
        for &(_, eq) in equity_curve {
            peak = peak.max(eq);
            if peak > 0.0 {
                let dd = (peak - eq) / peak;
                max_dd = f64::max(max_dd, dd);
            }
        }

        // Trade stats from realizing fills only.
        let closing: Vec<f64> = trades
            .iter()
            .map(|t| t.realized)
            .filter(|r| r.abs() > f64::EPSILON)
            .collect();
        let wins = closing.iter().filter(|r| **r > 0.0).count();
        let gross_profit: f64 = closing.iter().filter(|r| **r > 0.0).sum();
        let gross_loss: f64 = closing.iter().filter(|r| **r < 0.0).map(|r| r.abs()).sum();
        let win_rate = if !closing.is_empty() {
            wins as f64 / closing.len() as f64
        } else {
            0.0
        };
        let profit_factor = if gross_loss > 0.0 {
            gross_profit / gross_loss
        } else if gross_profit > 0.0 {
            f64::INFINITY
        } else {
            0.0
        };

        Metrics {
            total_return,
            annualized_return,
            annualized_volatility,
            sharpe,
            max_drawdown: max_dd,
            num_trades: trades.len(),
            win_rate,
            profit_factor,
        }
    }

    fn empty() -> Metrics {
        Metrics {
            total_return: 0.0,
            annualized_return: 0.0,
            annualized_volatility: 0.0,
            sharpe: 0.0,
            max_drawdown: 0.0,
            num_trades: 0,
            win_rate: 0.0,
            profit_factor: 0.0,
        }
    }
}

impl fmt::Display for Metrics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "  total return       : {:>8.2}%", self.total_return * 100.0)?;
        writeln!(f, "  annualized return  : {:>8.2}%", self.annualized_return * 100.0)?;
        writeln!(f, "  annualized vol     : {:>8.2}%", self.annualized_volatility * 100.0)?;
        writeln!(f, "  sharpe             : {:>8.2}", self.sharpe)?;
        writeln!(f, "  max drawdown       : {:>8.2}%", self.max_drawdown * 100.0)?;
        writeln!(f, "  trades             : {:>8}", self.num_trades)?;
        writeln!(f, "  win rate           : {:>8.2}%", self.win_rate * 100.0)?;
        write!(f, "  profit factor      : {:>8.2}", self.profit_factor)
    }
}
