//! `lym` — command-line entry point.
//!
//!   lym backtest --symbol EUR_USD --bars 2000 --fast 20 --slow 50
//!   lym paper    --symbol BTCUSDT --bars 1000
//!   lym data sample --bars 500 --out data/eurusd.csv

use anyhow::Result;
use clap::{Parser, Subcommand};
use lym_backtest::BacktestConfig;
use lym_core::{Symbol, TimeFrame};
use lym_data::{BinanceProvider, CsvProvider, MarketDataProvider, OandaProvider, SyntheticProvider};
use lym_engine::{EngineConfig, RiskManager, TradingEngine};
use lym_execution::{FillModel, PaperBroker};
use lym_strategy::MaCrossover;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser)]
#[command(name = "lym", version, about = "AI trading agent: FX + crypto research engine")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Backtest a strategy over historical (or synthetic) candles.
    Backtest(BacktestArgs),
    /// Paper-trade a strategy through the async engine + PaperBroker.
    Paper(PaperArgs),
    /// Data utilities.
    Data(DataArgs),
}

#[derive(Parser)]
struct BacktestArgs {
    #[arg(long, default_value = "EUR_USD")]
    symbol: String,
    #[arg(long, default_value_t = 2000)]
    bars: usize,
    #[arg(long, default_value_t = 20)]
    fast: usize,
    #[arg(long, default_value_t = 50)]
    slow: usize,
    #[arg(long, default_value_t = 100_000.0)]
    cash: f64,
    #[arg(long)]
    long_only: bool,
    #[arg(long, default_value_t = 1.0)]
    commission_bps: f64,
    #[arg(long, default_value_t = 2.0)]
    slippage_bps: f64,
    #[arg(long, default_value = "h1")]
    tf: String,
    #[arg(long)]
    start_price: Option<f64>,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    /// Load candles from a CSV instead of generating synthetic data.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Emit the full report as JSON (consumed by the Python bridge).
    #[arg(long)]
    json: bool,
}

#[derive(Parser)]
struct PaperArgs {
    #[arg(long, default_value = "BTCUSDT")]
    symbol: String,
    #[arg(long, default_value_t = 1000)]
    bars: usize,
    #[arg(long, default_value_t = 20)]
    fast: usize,
    #[arg(long, default_value_t = 50)]
    slow: usize,
    #[arg(long, default_value_t = 100_000.0)]
    cash: f64,
    #[arg(long, default_value_t = 1.0)]
    max_weight: f64,
    #[arg(long, default_value_t = 0.25)]
    max_dd: f64,
    #[arg(long, default_value = "h1")]
    tf: String,
    #[arg(long)]
    start_price: Option<f64>,
    #[arg(long, default_value_t = 7)]
    seed: u64,
}

#[derive(Parser)]
struct DataArgs {
    #[command(subcommand)]
    command: DataCommand,
}

#[derive(Subcommand)]
enum DataCommand {
    /// Generate synthetic candles and print or write them as CSV.
    Sample {
        #[arg(long, default_value = "EUR_USD")]
        symbol: String,
        #[arg(long, default_value_t = 500)]
        bars: usize,
        #[arg(long, default_value = "h1")]
        tf: String,
        #[arg(long)]
        start_price: Option<f64>,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Write to this path instead of stdout.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Fetch real candles from a live venue and print or write them as CSV.
    ///
    /// Binance public klines need no key. OANDA reads OANDA_API_TOKEN /
    /// OANDA_ENV from the environment (see .env.example).
    Fetch {
        /// "binance" or "oanda".
        #[arg(long)]
        provider: String,
        #[arg(long)]
        symbol: String,
        #[arg(long, default_value = "h1")]
        tf: String,
        #[arg(long, default_value_t = 500)]
        bars: usize,
        /// Write to this path instead of stdout.
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let cli = Cli::parse();
    match cli.command {
        Command::Backtest(args) => run_backtest(args).await,
        Command::Paper(args) => run_paper(args).await,
        Command::Data(args) => run_data(args).await,
    }
}

/// Serialize candles to CSV text with a header row.
fn candles_to_csv(candles: &[lym_core::Candle]) -> String {
    let mut buf = String::from("timestamp,open,high,low,close,volume\n");
    for c in candles {
        buf.push_str(&format!(
            "{},{:.8},{:.8},{:.8},{:.8},{:.4}\n",
            c.ts.timestamp(),
            c.open,
            c.high,
            c.low,
            c.close,
            c.volume
        ));
    }
    buf
}

fn write_or_print(buf: String, n: usize, out: Option<PathBuf>) -> Result<()> {
    match out {
        Some(path) => {
            std::fs::write(&path, buf)?;
            println!("wrote {n} candles to {}", path.display());
        }
        None => print!("{buf}"),
    }
    Ok(())
}

fn parse_tf(s: &str) -> Result<TimeFrame> {
    Ok(match s.to_ascii_lowercase().as_str() {
        "m1" => TimeFrame::M1,
        "m5" => TimeFrame::M5,
        "m15" => TimeFrame::M15,
        "h1" => TimeFrame::H1,
        "h4" => TimeFrame::H4,
        "d1" | "d" => TimeFrame::D1,
        other => anyhow::bail!("unknown timeframe '{other}' (use m1/m5/m15/h1/h4/d1)"),
    })
}

/// Reasonable starting price when generating synthetic data for a symbol.
fn default_start_price(symbol: &str) -> f64 {
    let s = symbol.to_ascii_uppercase();
    if s.contains("BTC") {
        30_000.0
    } else if s.contains("ETH") {
        2_000.0
    } else if s.contains('_') {
        // FX convention, e.g. EUR_USD / GBP_JPY.
        1.10
    } else if s.contains("USDT") {
        1.0
    } else {
        100.0
    }
}

async fn load_candles(
    symbol: &Symbol,
    tf: TimeFrame,
    bars: usize,
    start_price: f64,
    seed: u64,
    csv: Option<&PathBuf>,
) -> Result<Vec<lym_core::Candle>> {
    match csv {
        Some(path) => {
            let provider = CsvProvider::new(path.clone());
            Ok(provider.history(symbol, tf, bars).await?)
        }
        None => {
            let provider = SyntheticProvider::new(start_price, seed);
            Ok(provider.history(symbol, tf, bars).await?)
        }
    }
}

async fn run_backtest(args: BacktestArgs) -> Result<()> {
    let symbol = Symbol::new(args.symbol.clone());
    let tf = parse_tf(&args.tf)?;
    let start_price = args.start_price.unwrap_or_else(|| default_start_price(&args.symbol));

    let candles = load_candles(&symbol, tf, args.bars, start_price, args.seed, args.csv.as_ref()).await?;

    let strategy = Box::new(MaCrossover::new(args.fast, args.slow, args.long_only));
    let config = BacktestConfig {
        initial_cash: args.cash,
        fill_model: FillModel::new(args.commission_bps, args.slippage_bps),
        timeframe: tf,
        max_position_weight: 1.0,
    };

    let report = lym_backtest::run(strategy, &candles, config);

    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    println!("\n=== Backtest: {} on {} ===", report.strategy, report.symbol);
    println!("  bars               : {:>8}", candles.len());
    println!("  initial cash       : {:>8.2}", report.initial_cash);
    println!("  final equity       : {:>8.2}", report.final_equity);
    println!("{}", report.metrics);
    println!();
    Ok(())
}

async fn run_paper(args: PaperArgs) -> Result<()> {
    let symbol = Symbol::new(args.symbol.clone());
    let tf = parse_tf(&args.tf)?;
    let start_price = args.start_price.unwrap_or_else(|| default_start_price(&args.symbol));
    let candles = load_candles(&symbol, tf, args.bars, start_price, args.seed, None).await?;

    let strategy = Box::new(MaCrossover::new(args.fast, args.slow, false));
    let broker = Arc::new(PaperBroker::new(FillModel::default()));
    let risk = RiskManager::new(args.max_weight, args.max_dd);
    let mut engine = TradingEngine::new(
        symbol,
        strategy,
        broker,
        risk,
        EngineConfig { initial_cash: args.cash },
    );

    println!("\n=== Paper trading {} ({} bars) ===", args.symbol, candles.len());
    let summary = engine.run(&candles).await;
    println!("\n--- Summary ---");
    println!("  fills        : {}", summary.fills);
    println!("  realized pnl : {:.2}", summary.realized_pnl);
    println!("  final equity : {:.2}", summary.final_equity);
    println!("  halted       : {}", summary.halted);
    println!();
    Ok(())
}

async fn run_data(args: DataArgs) -> Result<()> {
    match args.command {
        DataCommand::Sample {
            symbol,
            bars,
            tf,
            start_price,
            seed,
            out,
        } => {
            let tf = parse_tf(&tf)?;
            let start_price = start_price.unwrap_or_else(|| default_start_price(&symbol));
            let candles =
                lym_data::synthetic_candles(&Symbol::new(symbol), tf, bars, start_price, seed);
            write_or_print(candles_to_csv(&candles), candles.len(), out)
        }
        DataCommand::Fetch {
            provider,
            symbol,
            tf,
            bars,
            out,
        } => {
            let tf = parse_tf(&tf)?;
            let sym = Symbol::new(symbol.clone());
            let candles = match provider.to_ascii_lowercase().as_str() {
                "binance" => {
                    let key = std::env::var("BINANCE_API_KEY").unwrap_or_default();
                    let secret = std::env::var("BINANCE_API_SECRET").unwrap_or_default();
                    // Use mainnet for market data by default (public, no key);
                    // only opt into testnet when explicitly requested.
                    let testnet = std::env::var("BINANCE_ENV")
                        .map(|v| v.eq_ignore_ascii_case("testnet"))
                        .unwrap_or(false);
                    let p = BinanceProvider::new(key, secret, testnet);
                    p.history(&sym, tf, bars).await?
                }
                "oanda" => {
                    let token = std::env::var("OANDA_API_TOKEN").unwrap_or_default();
                    let account = std::env::var("OANDA_ACCOUNT_ID").unwrap_or_default();
                    let practice = std::env::var("OANDA_ENV")
                        .map(|v| !v.eq_ignore_ascii_case("live"))
                        .unwrap_or(true);
                    let p = OandaProvider::new(token, account, practice);
                    p.history(&sym, tf, bars).await?
                }
                other => anyhow::bail!("unknown provider '{other}' (use binance or oanda)"),
            };
            eprintln!("fetched {} candles for {} from {}", candles.len(), symbol, provider);
            write_or_print(candles_to_csv(&candles), candles.len(), out)
        }
    }
}
