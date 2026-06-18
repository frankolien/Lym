use crate::indicators::Sma;
use crate::{Decision, Strategy};
use lym_core::Candle;

/// Classic moving-average crossover.
///
/// Goes long when the fast SMA is above the slow SMA, short (or flat, if
/// `long_only`) when it is below. `confidence` scales with the normalized gap
/// between the averages so the hybrid sizer has something to weight.
pub struct MaCrossover {
    fast: Sma,
    slow: Sma,
    fast_period: usize,
    slow_period: usize,
    long_only: bool,
}

impl MaCrossover {
    pub fn new(fast_period: usize, slow_period: usize, long_only: bool) -> Self {
        assert!(fast_period < slow_period, "fast period must be < slow period");
        MaCrossover {
            fast: Sma::new(fast_period),
            slow: Sma::new(slow_period),
            fast_period,
            slow_period,
            long_only,
        }
    }
}

impl Strategy for MaCrossover {
    fn name(&self) -> String {
        format!("ma_crossover({}/{})", self.fast_period, self.slow_period)
    }

    fn warmup(&self) -> usize {
        self.slow_period
    }

    fn on_candle(&mut self, candle: &Candle) -> Decision {
        let fast = self.fast.update(candle.close);
        let slow = self.slow.update(candle.close);

        match (fast, slow) {
            (Some(f), Some(s)) => {
                let gap = (f - s) / s; // relative separation
                // Confidence saturates as the gap widens (0.5% gap ~= full).
                let confidence = (gap.abs() / 0.005).min(1.0);
                if f > s {
                    Decision::new(1.0, confidence, format!("fast {f:.5} > slow {s:.5}"))
                } else if self.long_only {
                    Decision::new(0.0, confidence, format!("fast {f:.5} <= slow {s:.5} (flat)"))
                } else {
                    Decision::new(-1.0, confidence, format!("fast {f:.5} < slow {s:.5}"))
                }
            }
            _ => Decision::flat("warming up"),
        }
    }
}
