/// Pre-trade and portfolio-level risk controls.
///
/// - `sized_weight` clamps a strategy's requested exposure to a hard cap.
/// - `observe_equity` tracks the high-water mark and trips a kill-switch once
///   drawdown exceeds `max_drawdown`.
#[derive(Debug, Clone)]
pub struct RiskManager {
    max_position_weight: f64,
    max_drawdown: f64,
    peak_equity: f64,
    halted: bool,
}

impl RiskManager {
    pub fn new(max_position_weight: f64, max_drawdown: f64) -> Self {
        RiskManager {
            max_position_weight,
            max_drawdown,
            peak_equity: f64::MIN,
            halted: false,
        }
    }

    /// Clamp a desired target weight to the configured cap. Returns 0 if halted.
    pub fn sized_weight(&self, target: f64) -> f64 {
        if self.halted {
            return 0.0;
        }
        target.clamp(-self.max_position_weight, self.max_position_weight)
    }

    /// Update the equity high-water mark; returns `true` if the kill-switch is
    /// (now or already) tripped.
    pub fn observe_equity(&mut self, equity: f64) -> bool {
        self.peak_equity = self.peak_equity.max(equity);
        if self.peak_equity > 0.0 {
            let dd = (self.peak_equity - equity) / self.peak_equity;
            if dd >= self.max_drawdown {
                self.halted = true;
            }
        }
        self.halted
    }

    pub fn is_halted(&self) -> bool {
        self.halted
    }
}
