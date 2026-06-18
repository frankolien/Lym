//! `lym_native` — a Python extension module wrapping the Lym Rust core.
//!
//! Build it into your Python environment with:
//!
//!     pip install maturin
//!     cd crates/lym-py && maturin develop
//!
//! Then from Python:
//!
//!     import lym_native, json
//!     report = json.loads(lym_native.run_backtest_json("EUR_USD", bars=2000))
//!
//! The bridge returns JSON (rather than a native dict) to keep the FFI surface
//! tiny and robust across PyO3 versions; `lym.bridge` in the Python package
//! decodes it.

use lym_backtest::BacktestConfig;
use lym_core::{Symbol, TimeFrame};
use lym_data::synthetic_candles;
use lym_execution::FillModel;
use lym_strategy::MaCrossover;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

#[allow(clippy::too_many_arguments)]
#[pyfunction]
#[pyo3(signature = (
    symbol,
    bars = 2000,
    fast = 20,
    slow = 50,
    cash = 100_000.0,
    commission_bps = 1.0,
    slippage_bps = 2.0,
    long_only = false,
    seed = 42,
    start_price = 1.10,
))]
fn run_backtest_json(
    symbol: &str,
    bars: usize,
    fast: usize,
    slow: usize,
    cash: f64,
    commission_bps: f64,
    slippage_bps: f64,
    long_only: bool,
    seed: u64,
    start_price: f64,
) -> PyResult<String> {
    let sym = Symbol::new(symbol);
    let tf = TimeFrame::H1;
    let candles = synthetic_candles(&sym, tf, bars, start_price, seed);

    let strategy = Box::new(MaCrossover::new(fast, slow, long_only));
    let config = BacktestConfig {
        initial_cash: cash,
        fill_model: FillModel::new(commission_bps, slippage_bps),
        timeframe: tf,
        max_position_weight: 1.0,
    };

    let report = lym_backtest::run(strategy, &candles, config);
    serde_json::to_string(&report).map_err(|e| PyRuntimeError::new_err(e.to_string()))
}

#[pymodule]
fn lym_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__doc__", "Native Rust core for the Lym trading agent.")?;
    m.add_function(wrap_pyfunction!(run_backtest_json, m)?)?;
    Ok(())
}
