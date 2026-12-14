//! Strategy lab: replay every strategy on the live timeframes and pairs, with
//! costs, and say whether anything beats what is live.
//!
//! Runs as `MODE=lab`. Each signal bar is evaluated with the inputs the live
//! loop fetches: the last 250 trend candles including the one still forming
//! (rebuilt from signal bars, so nothing later is read) and the last 100
//! signal candles. Stops, targets, the trailing stop and costs follow the live
//! executor.
//!
//! One difference remains: the lab decides at each signal bar's close, while
//! live polls mid-bar on the ticker price. Before a strategy other than
//! `trend_pullback` goes live, live must evaluate it on closed bars too.
//!
//! History is split by time into an earlier `IN_SAMPLE_SHARE` and a later
//! out-of-sample period. A recommendation needs both, and is ranked on the
//! later one.
//!
//! `LAB_MARKET=futures` replays Binance USDⓈ-M perpetuals instead, from the
//! public data archive: every strategy also trades its short-side mirror, with
//! leverage up to `LEVERAGE` (default 3, maximum 50), funding every 8 hours,
//! futures fees, and no entry whose stop lies beyond the liquidation price.
//! `MARKET=futures` trades the same rules live (see `futures.rs`).
//!
//! The lab also sweeps `trend_pullback`'s EMA50 buffers (`EXIT_BUFFER_ATR` x
//! `ENTRY_BUFFER_ATR`) and recommends a pair under the same bars, reported as
//! `buffer_grid` in the `LAB_REPORT` line.

use crate::archive;
use crate::backtest;
use crate::config::Config;
use crate::costs::CostModel;
use crate::exchange::{Candle, MarketDataProvider};
use crate::strategies::{StrategyKind, REWARD_RISK};
use crate::strategy::{self, ShortDecision, Signal, StrategyParams};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde_json::json;
use tracing::{error, info, warn};

const DEFAULT_LAB_DAYS: u64 = 120;
/// Binance pagination makes very long windows slow; two years is plenty.
const MAX_LAB_DAYS: u64 = 730;
/// Fixed so the same candles always give the same report.
const MONTE_CARLO_SEED: u64 = 0x7e3_9e57;
const IN_SAMPLE_SHARE: f64 = 0.7;
/// Fewer out-of-sample trades than this is noise, not evidence.
const MIN_OOS_TRADES: usize = 30;
/// Required out-of-sample profit factor before anything is recommended.
const MIN_OOS_PROFIT_FACTOR: f64 = 1.1;
const MONTE_CARLO_RUNS: usize = 2_000;
const MONTE_CARLO_TRADES: usize = 100;
/// Same windows the live loop requests.
const TREND_WINDOW: usize = 250;
pub(crate) const SIGNAL_WINDOW: usize = 100;

/// Research: `LAB_SIGNAL_WINDOW` widens the signal-candle window (a channel
/// longer than 96 bars needs it); default `SIGNAL_WINDOW`.
pub(crate) fn signal_window() -> usize {
    std::env::var("LAB_SIGNAL_WINDOW")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|n| *n >= SIGNAL_WINDOW)
        .unwrap_or(SIGNAL_WINDOW)
}
/// Largest share of equity one entry may use, as in `risk.rs`. On futures
/// this is per unit of leverage.
const MAX_NOTIONAL_FRACTION: f64 = 0.95;
/// Highest leverage the futures lab accepts, as live does.
const MAX_LEVERAGE: f64 = 50.0;
const DEFAULT_LEVERAGE: f64 = 3.0;
/// Maintenance margin rate assumed for the liquidation price. Binance's lowest
/// BTC tier is 0.4%; rounded up so the estimate errs toward liquidating early.
const MAINT_MARGIN: f64 = 0.005;
/// Perpetuals fund every 8 hours.
const FUNDING_INTERVAL_MS: u64 = 8 * 3_600_000;
/// Funding events averaged to estimate the stretch the archive has not
/// published yet: the last ten days.
const FUNDING_ESTIMATE_EVENTS: usize = 30;

/// Where the lab trades.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Venue {
    /// USDⓈ-M perpetuals: shorts, leverage, funding and a liquidation price.
    /// Otherwise spot: long only, no leverage.
    futures: bool,
    /// Leverage set on the exchange, isolated margin. Caps notional at
    /// `MAX_NOTIONAL_FRACTION` x leverage and sets the liquidation price.
    leverage: f64,
    /// Research only (`LAB_FUNDING_MAX`, a per-8h decimal): no long while the
    /// last settled funding rate is above it, no short while it is below its
    /// negative. Crowded positioning tends to unwind against the crowd.
    funding_max: Option<f64>,
}

impl Venue {
    const SPOT: Venue = Venue {
        futures: false,
        leverage: 1.0,
        funding_max: None,
    };

    /// `LAB_MARKET=futures` with `LEVERAGE` (1-50, default 3); spot otherwise.
    fn from_env() -> Self {
        if std::env::var("LAB_MARKET").unwrap_or_default().trim() != "futures" {
            return Self::SPOT;
        }
        let leverage = std::env::var("LEVERAGE")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(DEFAULT_LEVERAGE)
            .clamp(1.0, MAX_LEVERAGE);
        let funding_max = std::env::var("LAB_FUNDING_MAX")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0);
        Venue {
            futures: true,
            leverage,
            funding_max,
        }
    }

    /// Whether the funding filter lets an entry on this side through.
    fn funding_allows(&self, short: bool, last_rate: Option<f64>) -> bool {
        match (self.funding_max, last_rate) {
            (Some(max), Some(rate)) => {
                if short {
                    rate >= -max
                } else {
                    rate <= max
                }
            }
            _ => true,
        }
    }

    fn name(&self) -> &'static str {
        if self.futures {
            "futures"
        } else {
            "spot"
        }
    }

    /// Price at which an isolated position at this leverage is liquidated, or
    /// `None` on spot.
    fn liquidation_price(&self, entry: f64, short: bool) -> Option<f64> {
        if !self.futures {
            return None;
        }
        let distance = 1.0 / self.leverage - MAINT_MARGIN;
        Some(if short {
            entry * (1.0 + distance)
        } else {
            entry * (1.0 - distance)
        })
    }
}

/// One pair's history: trend and signal candles, and funding events
/// `(time_ms, rate)` (empty on spot).
struct Feed {
    trend: Vec<Candle>,
    signal: Vec<Candle>,
    funding: Vec<(u64, f64)>,
    /// 1h candles, loaded only for the 1h timing filter (`ENTRY_RSI_1H`).
    hour: Vec<Candle>,
    /// Research: 5m or 15m candles for `LAB_STOP_INTERVAL` (empty otherwise).
    path: Vec<Candle>,
}

#[derive(Debug, Clone)]
struct LabTrade {
    strategy: StrategyKind,
    short: bool,
    entry_time: u64,
    exit_time: u64,
    /// Fill price at entry and the stop the trade started with (research
    /// output for `LAB_TRADES_CSV`).
    entry_price: f64,
    initial_stop: f64,
    /// Fill price at exit and the best price move our way before the exit
    /// bar, as a fraction of the entry (research output).
    exit_price: f64,
    peak_gain: f64,
    /// Pyramid research: the first fill's price and the adds filled.
    first_entry: f64,
    adds: u32,
    refused: u32,
    /// Notional still open at the exit, as a share of equity (research output,
    /// `LAB_TRADES_HELD=1`).
    held: f64,
    /// Net return on account equity, after fees, slippage and funding.
    ret: f64,
    out_of_sample: bool,
    /// How the trade ended: "stop", "target", "signal" or "end" (still open
    /// at the last bar). Empty until `simulate` tags it.
    reason: &'static str,
}

#[derive(Debug, Clone, Copy)]
struct OpenTrade {
    short: bool,
    entry_time: u64,
    entry_price: f64,
    stop: f64,
    /// The stop the trade was opened with; `stop` moves.
    initial_stop: f64,
    target: f64,
    /// Share of equity committed.
    notional: f64,
    /// Best price since entry, for the trailing stop: the highest high on a
    /// long, the lowest low on a short.
    extreme: f64,
    /// Research: the true best price since entry (`extreme` is the best price
    /// as of the last ratchet) and a stop held until the signal bar closes.
    best: f64,
    pending: Option<f64>,
    /// Trend ATR at entry, held fixed as the live executor does.
    atr_at_entry: f64,
    /// Funding paid so far as a share of equity; negative when received.
    funding: f64,
    /// Where the venue would liquidate, if it can.
    liquidation: Option<f64>,
    /// Net return already banked by a partial take-profit, as a share of
    /// equity; `notional` is what is still open.
    realized: f64,
    partial_done: bool,
    /// The lock rule has sold its share.
    locked: bool,
    /// Research: scaling into a winner (`LAB_PYRAMID_N`, `LAB_PYRAMID_STEP_ATR`).
    first_entry: f64,
    full_notional: f64,
    adds: u32,
    /// Adds the liquidation check refused (`LAB_PYRAMID_LIQ`); each uses up its step.
    refused: u32,
}

pub async fn run<M: MarketDataProvider>(client: &M, config: &Config) {
    let days = std::env::var("LAB_DAYS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|d| (1..=MAX_LAB_DAYS).contains(d))
        .unwrap_or(DEFAULT_LAB_DAYS);
    let venue = Venue::from_env();
    let costs = if venue.futures {
        CostModel::futures_from_env()
    } else {
        CostModel::from_env()
    };
    let params = StrategyParams::from_env();
    let live = config.strategy;
    let (Some(trend_ms), Some(signal_ms)) = (
        interval_ms(&config.trend_interval),
        interval_ms(&config.signal_interval),
    ) else {
        error!("lab: unsupported interval");
        return;
    };

    info!(
        "=== LAB === {days} days | {} | trend {} | signal {} | {} pairs | live: {}",
        if venue.futures {
            format!("futures {}x", venue.leverage)
        } else {
            "spot".to_string()
        },
        config.trend_interval,
        config.signal_interval,
        config.trading_pairs.len(),
        live.name()
    );

    let signal_bars = (days * 86_400_000 / signal_ms) as usize;
    let trend_bars = (signal_bars as u64 * signal_ms / trend_ms) as usize + TREND_WINDOW + 10;
    let http = reqwest::Client::new();

    let mut trades: Vec<LabTrade> = Vec::new();
    let mut feeds: Vec<Feed> = Vec::new();
    // Research: one row per closed trade when `LAB_TRADES_CSV` names a file.
    let mut csv = open_trades_csv();
    for symbol in &config.trading_pairs {
        let loaded = if venue.futures {
            load_futures(
                &http,
                symbol,
                config,
                trend_bars,
                trend_ms,
                signal_bars,
                signal_ms,
            )
            .await
        } else {
            load_spot(client, symbol, config, trend_bars, signal_bars).await
        };
        let feed = match loaded {
            Ok(feed) => feed,
            Err(e) => {
                error!("lab {symbol}: {e}");
                continue;
            }
        };
        let adds_csv = std::env::var("LAB_ADDS_CSV").ok().filter(|p| !p.trim().is_empty());
        if adds_csv.is_some() {
            if let Ok(mut g) = ADD_LOG.lock() {
                *g = Some(Vec::new());
            }
        }
        let found = simulate(
            &feed,
            config.risk_per_trade,
            &costs,
            &params,
            venue,
            &only_kinds(),
        );
        if let Some(path) = adds_csv {
            let rows = ADD_LOG.lock().ok().and_then(|mut g| g.take()).unwrap_or_default();
            write_adds_csv(&path, symbol, &rows);
        }
        info!("lab {symbol}: {} trades across strategies", found.len());
        if let Some(w) = csv.as_mut() {
            write_trades_csv(w, symbol, &found);
        }
        trades.extend(found);
        feeds.push(feed);
    }

    let mut report = build_report(&trades, live, days, config, venue);
    let grid = buffer_grid(&feeds, config.risk_per_trade, &costs, &params, venue);
    report["buffer_grid"] = buffer_grid_json(&grid, &params);
    print_table(&report);
    print_buffer_grid(&report["buffer_grid"]);
    // One line the Trading department parses; keep the prefix stable.
    println!("LAB_REPORT {report}");
}

/// `LAB_TRADES_CSV=<path>`: create the file and write its header. Opt-in; the
/// simulation does not read it.
fn open_trades_csv() -> Option<std::io::BufWriter<std::fs::File>> {
    use std::io::Write;
    let path = std::env::var("LAB_TRADES_CSV").ok().filter(|p| !p.trim().is_empty())?;
    match std::fs::File::create(&path) {
        Ok(f) => {
            let mut w = std::io::BufWriter::new(f);
            let _ = writeln!(
                w,
                "symbol,strategy,side,entry_time_ms,exit_time_ms,ret,out_of_sample,reason,entry_price,initial_stop,exit_price,peak_gain,first_entry,adds,refused{}",
                if trades_held() { ",held" } else { "" }
            );
            Some(w)
        }
        Err(e) => {
            error!("lab: cannot create LAB_TRADES_CSV {path}: {e}");
            None
        }
    }
}

fn write_adds_csv(path: &str, symbol: &str, rows: &[AddRow]) {
    use std::io::Write;
    let new = !std::path::Path::new(path).exists();
    let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let mut w = std::io::BufWriter::new(f);
    if new {
        let _ = writeln!(
            w,
            "symbol,strategy,entry_time_ms,first_entry,add_index,add_time_ms,level,fill,entry_before,notional_before,notional_after,avg_after,stop_after"
        );
    }
    for (strategy, entry_time, first_entry, a) in rows {
        let _ = writeln!(
            w,
            "{symbol},{strategy},{entry_time},{first_entry},{},{},{},{},{},{:e},{:e},{},{}",
            a.index, a.time, a.level, a.fill, a.entry_before, a.notional_before, a.notional_after, a.avg_after, a.stop_after
        );
    }
}

/// Research: `LAB_TRADES_HELD=1` adds the `held` column to `LAB_TRADES_CSV`.
fn trades_held() -> bool {
    std::env::var("LAB_TRADES_HELD").is_ok_and(|v| v.trim() == "1")
}

fn write_trades_csv(w: &mut impl std::io::Write, symbol: &str, trades: &[LabTrade]) {
    let held = trades_held();
    for t in trades {
        let _ = writeln!(
            w,
            "{symbol},{},{},{},{},{:e},{},{},{},{},{},{},{},{},{}{}",
            t.strategy.name(),
            if t.short { "short" } else { "long" },
            t.entry_time,
            t.exit_time,
            t.ret,
            t.out_of_sample,
            t.reason,
            t.entry_price,
            t.initial_stop,
            t.exit_price,
            t.peak_gain,
            t.first_entry,
            t.adds,
            t.refused,
            if held { format!(",{:e}", t.held) } else { String::new() }
        );
    }
    let _ = w.flush();
}

async fn load_spot<M: MarketDataProvider>(
    client: &M,
    symbol: &str,
    config: &Config,
    trend_bars: usize,
    signal_bars: usize,
) -> Result<Feed, String> {
    let trend = client
        .klines_extended(symbol, &config.trend_interval, trend_bars)
        .await
        .map_err(|e| format!("trend klines failed: {e}"))?;
    let signal = client
        .klines_extended(symbol, &config.signal_interval, signal_bars)
        .await
        .map_err(|e| format!("signal klines failed: {e}"))?;
    Ok(closed_only(Feed {
        hour: Vec::new(),
        path: Vec::new(),
        trend,
        signal,
        funding: Vec::new(),
    }))
}

/// Perpetual candles and funding from Binance's public archive, which answers
/// even where the futures API refuses service.
async fn load_futures(
    http: &reqwest::Client,
    symbol: &str,
    config: &Config,
    trend_bars: usize,
    trend_ms: u64,
    signal_bars: usize,
    signal_ms: u64,
) -> Result<Feed, String> {
    let end = lab_end_ms(now_ms());
    let trend_start = end.saturating_sub(trend_bars as u64 * trend_ms);
    let signal_start = end.saturating_sub(signal_bars as u64 * signal_ms);
    let trend =
        archive::futures_klines(http, symbol, &config.trend_interval, trend_start, end).await?;
    let signal =
        archive::futures_klines(http, symbol, &config.signal_interval, signal_start, end).await?;
    let mut funding = archive::funding_rates(http, symbol, signal_start, end).await?;
    let hour = if StrategyParams::from_env().entry_rsi_1h > 0.0 {
        archive::futures_klines(
            http,
            symbol,
            "1h",
            signal_start.saturating_sub(40 * 3_600_000),
            end,
        )
        .await?
    } else {
        Vec::new()
    };
    let path = match stop_interval() {
        Some(iv) if iv == "5m" || iv == "15m" => {
            let c = archive::futures_klines(http, symbol, iv, signal_start, end).await?;
            let ms: u64 = if iv == "5m" { 300_000 } else { 900_000 };
            let expected = (end - signal_start) / ms;
            warn!(
                "lab {symbol}: {} {iv} path candles loaded, {} expected, {} missing",
                c.len(),
                expected,
                expected.saturating_sub(c.len() as u64)
            );
            c
        }
        _ => Vec::new(),
    };
    if signal.is_empty() {
        return Err("no futures candles in the archive".into());
    }
    let last_bar = signal.last().map_or(end, |c| c.close_time);
    let archived = funding.len();
    extend_funding(&mut funding, last_bar);
    if funding.len() > archived {
        info!(
            "lab {symbol}: {} recent funding events not archived yet; estimated at the \
             last ten days' mean",
            funding.len() - archived
        );
    }
    Ok(closed_only(Feed {
        hour,
        path,
        trend,
        signal,
        funding,
    }))
}

/// Drop candles still forming: the lab only trades bars that have closed.
/// Where the replayed history ends: `LAB_END_DAYS_AGO` days before `now`
/// (futures only), so a rule can be checked on a period it was never tuned
/// on. Defaults to now.
fn lab_end_ms(now: u64) -> u64 {
    // Research: `LAB_NOW_MS` freezes the clock the window is counted back from
    // (the window start moves with the time of day otherwise).
    let now = std::env::var("LAB_NOW_MS").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(now);
    let days_ago = std::env::var("LAB_END_DAYS_AGO")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(0);
    now.saturating_sub(days_ago * 86_400_000)
}

fn closed_only(mut feed: Feed) -> Feed {
    let now = now_ms();
    feed.trend.retain(|c| c.close_time <= now);
    feed.signal.retain(|c| c.close_time <= now);
    feed.path.retain(|c| c.close_time <= now);
    feed
}

/// The archive publishes funding a month at a time, so the running month has
/// none. Fill it every 8 hours up to `until_ms` with the mean of the latest
/// archived rates, rather than pretend those positions paid nothing.
fn extend_funding(funding: &mut Vec<(u64, f64)>, until_ms: u64) {
    let Some(&(last, _)) = funding.last() else {
        return;
    };
    let recent = &funding[funding.len().saturating_sub(FUNDING_ESTIMATE_EVENTS)..];
    let mean = recent.iter().map(|(_, r)| r).sum::<f64>() / recent.len() as f64;
    let mut t = last + FUNDING_INTERVAL_MS;
    while t <= until_ms {
        funding.push((t, mean));
        t += FUNDING_INTERVAL_MS;
    }
}

/// Research: the candles on which the path inside a signal bar is resolved
/// (exit tests, add triggers): `LAB_STOP_INTERVAL=1h|15m|5m`; `LAB_STOP_HOURLY=1`
/// is an alias for `1h`. Unset: the signal bar itself.
fn stop_interval() -> Option<&'static str> {
    static IV: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
    *IV.get_or_init(|| {
        match std::env::var("LAB_STOP_INTERVAL").unwrap_or_default().trim() {
            "1h" => Some("1h"),
            "15m" => Some("15m"),
            "5m" => Some("5m"),
            _ if std::env::var("LAB_STOP_HOURLY").is_ok_and(|v| v.trim() == "1") => Some("1h"),
            _ => None,
        }
    })
}

/// Research: `LAB_RATCHET=bar` moves break-even, keep and trail only at the
/// close of each signal bar (from the best price since the last move); the
/// default `path` moves them on every path candle.
fn ratchet_bar() -> bool {
    std::env::var("LAB_RATCHET").is_ok_and(|v| v.trim() == "bar")
}

/// Research: `LAB_ADD_STOP=bar` holds the stop an add sets until the close of
/// the signal bar; default `now` (effective from the next path candle).
fn add_stop_bar() -> bool {
    std::env::var("LAB_ADD_STOP").is_ok_and(|v| v.trim() == "bar")
}

/// Research: `LAB_ONLY=<strategy name>` (or `LAB_ONLY_BREAKOUT=1`) simulates one
/// strategy only; its trades do not depend on the others.
fn only_kinds() -> Vec<StrategyKind> {
    let one = std::env::var("LAB_ONLY").unwrap_or_default();
    let one = one.trim();
    if !one.is_empty() {
        if let Some(k) = StrategyKind::ALL.iter().find(|k| k.name() == one) {
            return vec![*k];
        }
    }
    if std::env::var("LAB_ONLY_BREAKOUT").is_ok_and(|v| v.trim() == "1") {
        return vec![StrategyKind::Breakout];
    }
    StrategyKind::ALL.to_vec()
}

/// Replay one pair. Pure, so it is testable on synthetic candles.
fn simulate(
    feed: &Feed,
    risk_per_trade: f64,
    costs: &CostModel,
    params: &StrategyParams,
    venue: Venue,
    kinds: &[StrategyKind],
) -> Vec<LabTrade> {
    let (trend, signal) = (&feed.trend, &feed.signal);
    let mut trades = Vec::new();
    let Some(first) = signal.first() else {
        return trades;
    };
    let last = signal.last().map_or(first.close_time, |c| c.close_time);
    let split_time = first.open_time + ((last - first.open_time) as f64 * IN_SAMPLE_SHARE) as u64;

    let mut open: Vec<Option<OpenTrade>> = vec![None; kinds.len()];
    let mut closed_trend = 0usize;
    let mut next_funding = 0usize;
    let mut trend_view: Vec<Candle> = Vec::with_capacity(TREND_WINDOW);
    let mut closed_hour = 0usize;
    // Research ablation, off by default: `LAB_NO_SIGNAL_EXIT=1` keeps a trade
    // open until its stop (or the end of the window) instead of closing it on
    // the strategy's own exit signal.
    let no_signal_exit = std::env::var("LAB_NO_SIGNAL_EXIT").is_ok_and(|v| v.trim() == "1");
    let sig_window = signal_window();
    let path_iv = stop_interval();
    let ratchet_on_bar = ratchet_bar();

    for j in 0..signal.len() {
        let bar = &signal[j];
        while closed_trend < trend.len() && trend[closed_trend].close_time <= bar.close_time {
            closed_trend += 1;
        }

        // Exits on resting levels first, against this bar's range, for
        // positions opened on an earlier bar. A bar that touches both resolves
        // as the stop; a bar that opens through the stop fills at its open.
        // Research: `LAB_STOP_HOURLY=1` manages stops, partials and adds on the
        // 1h candles inside this signal bar instead of on the bar itself (entries,
        // signal exits, the lock and funding stay on the signal bar).
        let subs: Vec<&Candle> = {
            let src: &[Candle] = match path_iv {
                Some("1h") => &feed.hour,
                Some(_) => &feed.path,
                None => &[],
            };
            let lo = src.partition_point(|h| h.open_time < bar.open_time);
            let hi = src.partition_point(|h| h.close_time <= bar.close_time);
            let cs = src.get(lo..hi.max(lo)).unwrap_or(&[]);
            if cs.is_empty() { vec![bar] } else { cs.iter().collect() }
        };
        let n_subs = subs.len();
        for (k, slot) in open.iter_mut().enumerate() {
            for (si, bar) in subs.iter().copied().enumerate() {
                let last_sub = si + 1 == n_subs;
                let Some(pos) = slot.as_mut() else { break };
                // A stop touched in the same bar wins, as everywhere in the lab.
                let stopped = if pos.short {
                    bar.high >= effective_stop(pos, params)
                } else {
                    bar.low <= effective_stop(pos, params)
                };
                if !stopped {
                    take_partial(pos, bar, params, venue, costs);
                }
                if let Some((price, resting)) = exit_on_bar(pos, bar, params, costs) {
                    let (price, resting) = venue_fill(pos, price, resting, venue, costs);
                    let mut t = close(kinds[k], pos, price, resting, bar, split_time, costs);
                    t.reason = if resting { "target" } else { "stop" };
                    trades.push(t);
                    *slot = None;
                } else {
                    // Ratchet after the exit test, never before it.
                    if pos.short {
                        pos.best = pos.best.min(bar.low);
                    } else {
                        pos.best = pos.best.max(bar.high);
                    }
                    if !ratchet_on_bar || last_sub {
                        pos.extreme = pos.best;
                        if params.breakeven_reached(pos.short, pos.entry_price, pos.extreme, venue.leverage)
                        {
                            pos.stop = if pos.short {
                                pos.stop.min(pos.entry_price)
                            } else {
                                pos.stop.max(pos.entry_price)
                            };
                        }
                        ratchet_ladder(pos);
                    }
                    if let Some(info) = add_to_winner(pos, bar, costs, params) {
                        log_add(kinds[k].name(), pos, info);
                        // Research: `LAB_PYRAMID_SAMEBAR` lets the add's new stop act
                        // inside the bar that made the add (the live bot watches the
                        // mark every few minutes).
                        let sb = pyramid_samebar();
                        if sb > 0 {
                            let stop = effective_stop(pos, params);
                            // 1: the bar's extreme counts (upper bound on how often it
                            // hits); 2: only a close beyond the stop counts (the stop
                            // certainly hit; lower bound); 3: replay the bar's hourly
                            // candles after the one that made the add.
                            let mut fill_at = None;
                            if sb == 3 {
                                let hours: Vec<&Candle> = feed
                                    .hour
                                    .iter()
                                    .filter(|h| h.open_time >= bar.open_time && h.close_time <= bar.close_time)
                                    .collect();
                                let first = hours.iter().position(|h| {
                                    if pos.short { h.low <= info.level } else { h.high >= info.level }
                                });
                                if let Some(i0) = first {
                                    for (i, h) in hours.iter().enumerate().skip(i0) {
                                        let beyond = |x: f64| if pos.short { x >= stop } else { x <= stop };
                                        let hit = if i == i0 { beyond(h.close) } else if pos.short { h.high >= stop } else { h.low <= stop };
                                        if hit {
                                            fill_at = Some(if pos.short { stop.max(if i == i0 { 0.0 } else { h.open }) } else { stop.min(if i == i0 { f64::MAX } else { h.open }) });
                                            break;
                                        }
                                    }
                                }
                            } else {
                                let probe = match (sb, pos.short) {
                                    (2, _) => bar.close,
                                    (_, false) => bar.low,
                                    (_, true) => bar.high,
                                };
                                if if pos.short { probe >= stop } else { probe <= stop } {
                                    fill_at = Some(stop);
                                }
                            }
                            if let Some(px) = fill_at {
                                let fill = if pos.short { costs.buy_fill(px) } else { costs.sell_fill(px) };
                                let mut t = close(kinds[k], pos, fill, false, bar, split_time, costs);
                                t.reason = "stop";
                                trades.push(t);
                                *slot = None;
                            }
                        }
                    }
                    if last_sub {
                        if let Some(pos) = slot.as_mut() {
                            if let Some(p) = pos.pending.take() {
                                pos.stop = if pos.short { pos.stop.min(p) } else { pos.stop.max(p) };
                            }
                        }
                    }
                }
            }
        }

        // Funding settled during this bar, on what is still open, at the
        // bar's close as the mark. Longs pay a positive rate, shorts receive.
        while next_funding < feed.funding.len() && feed.funding[next_funding].0 <= bar.close_time {
            accrue_funding(&mut open, feed.funding[next_funding].1, bar.close);
            next_funding += 1;
        }

        if closed_trend < 200 || j + 1 < 35 {
            continue;
        }

        // What the venue reports at this bar: the closed trend candles plus
        // the one still forming, rebuilt from signal bars so nothing later
        // than this bar is read.
        trend_view.clear();
        let forming = trend
            .get(closed_trend)
            .and_then(|next| backtest::partial_daily(&signal[..=j], next.open_time));
        let keep = TREND_WINDOW - usize::from(forming.is_some());
        trend_view.extend_from_slice(&trend[closed_trend.saturating_sub(keep)..closed_trend]);
        trend_view.extend(forming);

        let signal_view = &signal[(j + 1).saturating_sub(sig_window)..=j];
        let Some(snap) = strategy::compute_indicators(&trend_view, signal_view, bar.close) else {
            continue;
        };
        for pos in open.iter_mut().flatten() {
            lock_on_extreme(pos, snap.rsi_14, bar.close, params, costs);
        }
        // 1h RSI as of this bar's close: only hours that have closed.
        while closed_hour < feed.hour.len() && feed.hour[closed_hour].close_time <= bar.close_time {
            closed_hour += 1;
        }
        let volume_ok = params.entry_volume_mult <= 0.0 || {
            let prior = &signal[j.saturating_sub(20)..j];
            let mean = prior.iter().map(|c| c.volume).sum::<f64>() / prior.len().max(1) as f64;
            prior.len() == 20 && bar.volume >= params.entry_volume_mult * mean
        };
        let rsi_1h = if params.entry_rsi_1h > 0.0 && closed_hour >= 30 {
            let closes: Vec<f64> = feed.hour[closed_hour.saturating_sub(100)..closed_hour]
                .iter()
                .map(|c| c.close)
                .collect();
            crate::indicators::rsi(&closes, 14)
                .last()
                .copied()
                .filter(|v| v.is_finite())
        } else {
            None
        };

        for (k, &kind) in kinds.iter().enumerate() {
            match open[k] {
                Some(pos) if pos.short => {
                    if !no_signal_exit
                        && kind.evaluate_short(&snap, signal_view, params) == ShortDecision::Cover
                    {
                        let price = costs.buy_fill(bar.close);
                        let mut t = close(kind, &pos, price, false, bar, split_time, costs);
                        t.reason = "signal";
                        trades.push(t);
                        open[k] = None;
                    }
                }
                Some(pos) => {
                    let decision = kind.evaluate("LAB", &snap, signal_view, params);
                    if !no_signal_exit && decision.signal == Signal::Sell {
                        let price = costs.sell_fill(bar.close);
                        let mut t = close(kind, &pos, price, false, bar, split_time, costs);
                        t.reason = "signal";
                        trades.push(t);
                        open[k] = None;
                    }
                }
                None => {
                    let decision = kind.evaluate("LAB", &snap, signal_view, params);
                    let last_rate = next_funding.checked_sub(1).map(|i| feed.funding[i].1);
                    open[k] = if decision.signal == Signal::Buy {
                        if timing_blocks(false, rsi_1h, params) || !volume_ok {
                            continue;
                        }
                        if !venue.funding_allows(false, last_rate) {
                            continue;
                        }
                        let entry_price = costs.buy_fill(decision.entry_price);
                        open_position(
                            false,
                            entry_price,
                            decision.stop_loss,
                            decision.atr,
                            bar,
                            risk_per_trade,
                            venue,
                        )
                    } else if venue.futures {
                        match kind.evaluate_short(&snap, signal_view, params) {
                            ShortDecision::Enter { stop_loss }
                                if venue.funding_allows(true, last_rate)
                                    && !timing_blocks(true, rsi_1h, params)
                                    && volume_ok =>
                            {
                                open_position(
                                    true,
                                    costs.sell_fill(bar.close),
                                    stop_loss,
                                    snap.atr_14,
                                    bar,
                                    risk_per_trade,
                                    venue,
                                )
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                }
            }
        }
    }

    // Anything still open is marked to the last close.
    if let Some(bar) = signal.last() {
        for (k, slot) in open.iter().enumerate() {
            if let Some(pos) = slot {
                let price = if pos.short {
                    costs.buy_fill(bar.close)
                } else {
                    costs.sell_fill(bar.close)
                };
                let mut t = close(kinds[k], pos, price, false, bar, split_time, costs);
                t.reason = "end";
                trades.push(t);
            }
        }
    }
    trades
}

/// One funding settlement at `rate` on every open position, marked at
/// `mark`: a long pays a positive rate, a short receives it.
fn accrue_funding(open: &mut [Option<OpenTrade>], rate: f64, mark: f64) {
    for pos in open.iter_mut().flatten() {
        let notional = pos.notional * mark / pos.entry_price;
        pos.funding += if pos.short { -rate } else { rate } * notional;
    }
}

/// Size and open a position at `entry_price`, or `None` when the stop is on
/// the wrong side or no closer than the liquidation price: a trade the venue
/// would close before its own stop is not taken.
fn open_position(
    short: bool,
    entry_price: f64,
    stop: f64,
    atr: f64,
    bar: &Candle,
    risk_per_trade: f64,
    venue: Venue,
) -> Option<OpenTrade> {
    let risk = if short {
        stop - entry_price
    } else {
        entry_price - stop
    };
    let stop_pct = risk / entry_price;
    if !(stop_pct > 0.0 && stop_pct.is_finite()) {
        return None;
    }
    let liquidation = venue.liquidation_price(entry_price, short);
    if let Some(liq) = liquidation {
        if (short && stop >= liq) || (!short && stop <= liq) {
            return None;
        }
    }
    // The target is re-derived from the fill, as the live executor does.
    let target = if short {
        entry_price - REWARD_RISK * risk
    } else {
        entry_price + REWARD_RISK * risk
    };
    Some(OpenTrade {
        short,
        entry_time: bar.close_time,
        entry_price,
        stop,
        initial_stop: stop,
        target,
        notional: (risk_per_trade / stop_pct).min(MAX_NOTIONAL_FRACTION * venue.leverage),
        extreme: entry_price,
        best: entry_price,
        pending: None,
        atr_at_entry: atr,
        funding: 0.0,
        liquidation,
        realized: 0.0,
        partial_done: false,
        locked: false,
        first_entry: entry_price,
        full_notional: 0.0,
        adds: 0,
        refused: 0,
    })
    .map(start_pyramid)
}

fn pyramid() -> (u32, f64) {
    let n = std::env::var("LAB_PYRAMID_N").ok().and_then(|v| v.parse().ok()).unwrap_or(0u32);
    let step = std::env::var("LAB_PYRAMID_STEP_ATR")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0f64);
    (n, step)
}

/// With pyramiding on, the first fill is one of `n` equal parts.
fn start_pyramid(mut pos: OpenTrade) -> OpenTrade {
    let (n, _) = pyramid();
    if n > 1 {
        pos.full_notional = pos.notional;
        pos.notional /= f64::from(n);
    }
    pos
}

/// One add, for the research log (`LAB_ADDS_CSV`).
#[derive(Debug, Clone, Copy)]
struct AddInfo {
    time: u64,
    index: u32,
    level: f64,
    fill: f64,
    entry_before: f64,
    notional_before: f64,
    notional_after: f64,
    avg_after: f64,
    stop_after: f64,
}

/// Rows of `LAB_ADDS_CSV`, collected only while the main simulation of a
/// symbol runs (the buffer grid re-simulates and must not log).
type AddRow = (&'static str, u64, f64, AddInfo);
static ADD_LOG: std::sync::Mutex<Option<Vec<AddRow>>> = std::sync::Mutex::new(None);

fn log_add(strategy: &'static str, pos: &OpenTrade, info: AddInfo) {
    if let Ok(mut g) = ADD_LOG.lock() {
        if let Some(v) = g.as_mut() {
            v.push((strategy, pos.entry_time, pos.first_entry, info));
        }
    }
}

/// Research: `LAB_PYRAMID_STOP` = `S1` (on each add the stop keeps half of the
/// gain made before it, measured on the size held before, as the live rule for
/// the owner's positions) or `S2` (the first add moves the stop to at least the
/// first fill's price). Unset: the stop is left alone.
/// Research: `LAB_PYRAMID_LIQ=f:div` refuses an add whose stop would lie beyond
/// a lone cross-margin liquidation price, with the first fill sized for entry
/// risk `f` and the equity divided by `div` (positions sharing it).
fn pyramid_liq() -> Option<(f64, f64)> {
    let v = std::env::var("LAB_PYRAMID_LIQ").ok()?;
    let (f, d) = v.split_once(':')?;
    Some((f.trim().parse().ok()?, d.trim().parse().ok()?))
}

/// An add smaller than this share of a part is skipped (live: below the
/// smallest order), `LAB_PYRAMID_MAXX`.
const MAXX_MIN_ADD: f64 = 0.10;

/// Research: `LAB_PYRAMID_MAXX=f:X:C`. The first fill is `m1 = min(f / stop_pct,
/// C)` times the account (stop_pct = the initial stop's distance over the
/// entry price, C = the per-slot margin cap), and an add is cut so that the
/// whole position never exceeds `X` times the equity (entry equity plus the
/// position's unrealised gain at the add price): the add is
/// `clamp(X x equity / m1 - parts held, 0, 1)` of a part, and below
/// `MAXX_MIN_ADD` of a part it is skipped and uses up its step (counted in
/// `refused`). The liquidation check of `LAB_PYRAMID_LIQ` then uses the same
/// capped scale. Unset: as before.
fn pyramid_maxx() -> Option<(f64, f64, f64)> {
    let v = std::env::var("LAB_PYRAMID_MAXX").ok()?;
    let mut it = v.split(':').map(|p| p.trim().parse::<f64>().ok());
    let (f, x, c) = (it.next()??, it.next()??, it.next()??);
    if it.next().is_some() || ![f, x, c].iter().all(|v| v.is_finite() && *v > 0.0) {
        return None;
    }
    Some((f, x, c))
}

/// Research: share of the pre-add gain S1 keeps (`LAB_PYRAMID_KEEP`, default 0.5).
fn pyramid_keep() -> f64 {
    std::env::var("LAB_PYRAMID_KEEP")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| (0.0..=1.0).contains(v))
        .unwrap_or(0.5)
}

fn pyramid_samebar() -> u8 {
    match std::env::var("LAB_PYRAMID_SAMEBAR").unwrap_or_default().trim() {
        "1" => 1,
        "2" => 2,
        "3" => 3,
        _ => 0,
    }
}

fn pyramid_stop_rule() -> u8 {
    match std::env::var("LAB_PYRAMID_STOP").unwrap_or_default().trim() {
        "S1" => 1,
        "S2" => 2,
        _ => 0,
    }
}

/// After the exit test on a bar: add the next part when the bar has reached
/// `adds + 1` steps of ATR beyond the first fill. The average entry moves;
/// the stop does not (unless `LAB_PYRAMID_STOP` says so).
fn add_to_winner(
    pos: &mut OpenTrade,
    bar: &Candle,
    costs: &CostModel,
    params: &StrategyParams,
) -> Option<AddInfo> {
    let (n, step) = pyramid();
    if n <= 1 || pos.adds + pos.refused + 1 >= n || !pos.atr_at_entry.is_finite() || pos.atr_at_entry <= 0.0 {
        return None;
    }
    let dist = f64::from(pos.adds + pos.refused + 1) * step * pos.atr_at_entry;
    let (reached, level) = if pos.short {
        let l = pos.first_entry - dist;
        (bar.low <= l, l.min(bar.open))
    } else {
        let l = pos.first_entry + dist;
        (bar.high >= l, l.max(bar.open))
    };
    if !reached {
        return None;
    }
    let price = if pos.short { costs.sell_fill(level) } else { costs.buy_fill(level) };
    // Research: `LAB_PYRAMID_MAXX=f:X:C` (see `pyramid_maxx`): live-equivalent
    // size caps. `maxx_scale` turns lab notional into account multiples.
    let mut frac = 1.0;
    let mut maxx_scale = None;
    if let Some((f, x, c)) = pyramid_maxx() {
        let first_part = pos.full_notional / f64::from(n);
        let sp = (pos.first_entry - pos.initial_stop).abs() / pos.first_entry;
        if !(first_part > 0.0 && sp > 0.0 && sp.is_finite()) {
            return None;
        }
        let m1 = (f / sp).min(c);
        let parts_held = pos.notional / first_part;
        let dir = if pos.short { -1.0 } else { 1.0 };
        let equity = 1.0 + dir * parts_held * m1 * (level / pos.entry_price - 1.0);
        let held_at_mark = parts_held * level / pos.entry_price;
        frac = (x * equity / m1 - held_at_mark).clamp(0.0, 1.0);
        if frac < MAXX_MIN_ADD {
            // Too small to be worth an order: the step is used up, as live.
            pos.refused += 1;
            return None;
        }
        maxx_scale = Some(m1 / first_part);
    }
    let backup = *pos;
    let part = pos.full_notional / f64::from(n) * frac;
    let notional_before = pos.notional;
    let entry_before = pos.entry_price;
    let qty_before = pos.notional / pos.entry_price;
    let qty = qty_before + part / price;
    pos.notional += part;
    pos.entry_price = pos.notional / qty;
    pos.adds += 1;
    let stop_before = pos.stop;
    match pyramid_stop_rule() {
        1 => {
            let gain = qty_before
                * if pos.short { entry_before - level } else { level - entry_before };
            let locked = pyramid_keep() * gain.max(0.0) / qty;
            let wanted = if pos.short {
                pos.entry_price - locked
            } else {
                pos.entry_price + locked
            };
            let ok = if pos.short { wanted > level } else { wanted < level };
            let target = if ok { wanted } else { pos.entry_price };
            pos.stop = if pos.short { pos.stop.min(target) } else { pos.stop.max(target) };
        }
        2 if pos.adds == 1 => {
            pos.stop = if pos.short {
                pos.stop.min(pos.first_entry)
            } else {
                pos.stop.max(pos.first_entry)
            };
        }
        _ => {}
    }
    if let Some((f, div)) = pyramid_liq() {
        let scale = maxx_scale.unwrap_or(100.0 * f * f64::from(n));
        let dir = if pos.short { -1.0 } else { 1.0 };
        let equity = (1.0 + dir * notional_before * scale * (level / entry_before - 1.0)) / div;
        let qty_live = pos.notional * scale / pos.entry_price;
        let cushion = (equity - 0.005 * qty_live * level) / qty_live;
        let liq = if pos.short { level + cushion } else { level - cushion };
        let stop = effective_stop(pos, params);
        let beyond = if pos.short { stop >= liq } else { stop <= liq };
        if cushion <= 0.0 || beyond {
            *pos = backup;
            pos.refused += 1;
            return None;
        }
    }
    let stop_after = effective_stop(pos, params);
    if add_stop_bar() && pos.stop != stop_before {
        // Research: the new stop only takes effect at the close of the signal bar.
        let p = pos.stop;
        pos.stop = stop_before;
        pos.pending = Some(match pos.pending {
            Some(q) => if pos.short { q.min(p) } else { q.max(p) },
            None => p,
        });
    }
    Some(AddInfo {
        time: bar.close_time,
        index: pos.adds,
        level,
        fill: price,
        entry_before,
        notional_before,
        notional_after: pos.notional,
        avg_after: pos.entry_price,
        stop_after,
    })
}

/// Whether a resting stop or target fills inside `bar`, and at what price.
///
/// A bar that touches both resolves as the stop, the conservative reading. A
/// bar that opens through a level fills at the open: a stop then fills worse
/// than its trigger, a target better than its limit. A gap past the
/// liquidation price fills there instead: the venue closes the position, and
/// the margin is all that is lost.
fn exit_on_bar(
    pos: &OpenTrade,
    bar: &Candle,
    params: &StrategyParams,
    costs: &CostModel,
) -> Option<(f64, bool)> {
    let stop = effective_stop(pos, params);
    let trailing = params.trailing_stop_atr > 0.0;
    if pos.short {
        if bar.high >= stop {
            let fill = costs.buy_fill(stop.max(bar.open));
            Some((pos.liquidation.map_or(fill, |liq| fill.min(liq)), false))
        } else if !trailing && bar.low <= pos.target {
            Some((costs.limit_fill(pos.target.min(bar.open)), true))
        } else {
            None
        }
    } else if bar.low <= stop {
        let fill = costs.sell_fill(stop.min(bar.open));
        Some((pos.liquidation.map_or(fill, |liq| fill.max(liq)), false))
    } else if !trailing && bar.high >= pos.target {
        Some((costs.limit_fill(pos.target.max(bar.open)), true))
    } else {
        None
    }
}

/// Live futures targets are `TAKE_PROFIT_MARKET` orders: they fill as takers
/// with slippage, not as the resting limit the spot OCO uses.
fn venue_fill(
    pos: &OpenTrade,
    price: f64,
    resting: bool,
    venue: Venue,
    costs: &CostModel,
) -> (f64, bool) {
    if !(venue.futures && resting) {
        return (price, resting);
    }
    let fill = if pos.short {
        costs.buy_fill(price)
    } else {
        costs.sell_fill(price)
    };
    (fill, false)
}

/// Research: `LAB_PROFIT_LADDER` = `gain:lock,...` in price percent. Once the
/// best price has moved `gain` % our way, the stop is at least `lock` % in
/// profit.
fn profit_ladder() -> &'static [(f64, f64)] {
    static LADDER: std::sync::OnceLock<Vec<(f64, f64)>> = std::sync::OnceLock::new();
    LADDER.get_or_init(|| {
        std::env::var("LAB_PROFIT_LADDER")
            .unwrap_or_default()
            .split(',')
            .filter_map(|p| {
                let (g, l) = p.split_once(':')?;
                Some((g.trim().parse().ok()?, l.trim().parse().ok()?))
            })
            .collect()
    })
}

fn ratchet_ladder(pos: &mut OpenTrade) {
    let gain = if pos.short {
        (pos.entry_price - pos.extreme) / pos.entry_price
    } else {
        (pos.extreme - pos.entry_price) / pos.entry_price
    } * 100.0;
    for &(at, lock) in profit_ladder() {
        if gain >= at {
            let level = if pos.short {
                pos.entry_price * (1.0 - lock / 100.0)
            } else {
                pos.entry_price * (1.0 + lock / 100.0)
            };
            pos.stop = if pos.short { pos.stop.min(level) } else { pos.stop.max(level) };
        }
    }
}

/// Research: `LAB_TIGHT_AFTER_ATR` and `LAB_TIGHT_TRAIL_ATR`: once the best
/// price is that many ATR our way, trail at the tighter multiple.
fn tight_trail() -> (f64, f64) {
    let get = |k: &str| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    (get("LAB_TIGHT_AFTER_ATR"), get("LAB_TIGHT_TRAIL_ATR"))
}

/// The stop as the live executor holds it: the chandelier trail when
/// `TRAILING_STOP_ATR` is set, never looser than the initial stop.
fn effective_stop(pos: &OpenTrade, params: &StrategyParams) -> f64 {
    if params.trailing_stop_atr <= 0.0 || !pos.atr_at_entry.is_finite() || pos.atr_at_entry <= 0.0 {
        return pos.stop;
    }
    let moved = if pos.short {
        pos.entry_price - pos.extreme
    } else {
        pos.extreme - pos.entry_price
    } / pos.atr_at_entry;
    let (after, tight) = tight_trail();
    let mult = if after > 0.0 && tight > 0.0 && moved >= after {
        tight.min(params.trailing_stop_atr)
    } else {
        params.trailing_stop_atr
    };
    let trail = mult * pos.atr_at_entry;
    let stop = if pos.short {
        pos.stop.min(pos.extreme + trail)
    } else {
        pos.stop.max(pos.extreme - trail)
    };
    keep_share(pos, stop)
}

/// Research: `LAB_KEEP_PCT` of the best gain is kept once that gain is at
/// least `LAB_KEEP_FROM` price percent.
fn keep_share(pos: &OpenTrade, stop: f64) -> f64 {
    let get = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let (keep, from) = (get("LAB_KEEP_PCT") / 100.0, get("LAB_KEEP_FROM"));
    if keep <= 0.0 {
        return stop;
    }
    let peak = if pos.short {
        pos.entry_price - pos.extreme
    } else {
        pos.extreme - pos.entry_price
    };
    if peak / pos.entry_price * 100.0 < from {
        return stop;
    }
    if pos.short {
        stop.min(pos.entry_price - keep * peak)
    } else {
        stop.max(pos.entry_price + keep * peak)
    }
}

/// 1h timing: no short into an oversold hour, no long into an overbought one.
fn timing_blocks(short: bool, rsi_1h: Option<f64>, params: &StrategyParams) -> bool {
    let (Some(rsi), true) = (rsi_1h, params.entry_rsi_1h > 0.0) else {
        return false;
    };
    if short {
        rsi < params.entry_rsi_1h
    } else {
        rsi > 100.0 - params.entry_rsi_1h
    }
}

/// The lock rule: with the daily RSI at an extreme in the trade's favour and
/// the trade in profit at this close, sell `lock_share` of it at market,
/// once.
fn lock_on_extreme(
    pos: &mut OpenTrade,
    rsi: f64,
    close: f64,
    params: &StrategyParams,
    costs: &CostModel,
) {
    if pos.locked || params.lock_rsi <= 0.0 || params.lock_share <= 0.0 || !rsi.is_finite() {
        return;
    }
    let extreme = if pos.short {
        rsi < params.lock_rsi
    } else {
        rsi > 100.0 - params.lock_rsi
    };
    let in_profit = if pos.short {
        close < pos.entry_price
    } else {
        close > pos.entry_price
    };
    if !(extreme && in_profit) {
        return;
    }
    let price = if pos.short {
        costs.buy_fill(close)
    } else {
        costs.sell_fill(close)
    };
    bank_share(pos, price, params.lock_share, false, costs);
    pos.locked = true;
}

/// Close `share` of what is open at `price` and bank its net return.
fn bank_share(pos: &mut OpenTrade, price: f64, share: f64, resting: bool, costs: &CostModel) {
    let notional = pos.notional * share;
    let moved = price / pos.entry_price - 1.0;
    let gross = notional * if pos.short { -moved } else { moved };
    let exit_notional = notional * price / pos.entry_price;
    let fees = costs.taker_cost(notional)
        + if resting {
            costs.maker_cost(exit_notional)
        } else {
            costs.taker_cost(exit_notional)
        };
    pos.realized += gross - fees;
    pos.notional -= notional;
}

/// With the trailing stop on, sell `partial_tp_share` of the position the
/// first time a bar reaches the 2R level, as a market take-profit does.
fn take_partial(
    pos: &mut OpenTrade,
    bar: &Candle,
    params: &StrategyParams,
    venue: Venue,
    costs: &CostModel,
) {
    let share = params.partial_tp_share;
    if pos.partial_done || share <= 0.0 || params.trailing_stop_atr <= 0.0 {
        return;
    }
    let reached = if pos.short {
        bar.low <= pos.target
    } else {
        bar.high >= pos.target
    };
    if !reached {
        return;
    }
    let level = if pos.short {
        pos.target.min(bar.open)
    } else {
        pos.target.max(bar.open)
    };
    let (price, resting) = venue_fill(pos, level, true, venue, costs);
    let part = OpenTrade {
        notional: pos.notional * share,
        funding: 0.0,
        realized: 0.0,
        ..*pos
    };
    let moved = price / part.entry_price - 1.0;
    let gross = part.notional * if part.short { -moved } else { moved };
    let exit_notional = part.notional * price / part.entry_price;
    let fees = costs.taker_cost(part.notional)
        + if resting {
            costs.maker_cost(exit_notional)
        } else {
            costs.taker_cost(exit_notional)
        };
    pos.realized += gross - fees;
    pos.notional *= 1.0 - share;
    pos.partial_done = true;
}

fn close(
    strategy: StrategyKind,
    pos: &OpenTrade,
    exit_price: f64,
    resting: bool,
    bar: &Candle,
    split_time: u64,
    costs: &CostModel,
) -> LabTrade {
    let moved = exit_price / pos.entry_price - 1.0;
    let gross = pos.notional * if pos.short { -moved } else { moved };
    let exit_notional = pos.notional * exit_price / pos.entry_price;
    let fees = costs.taker_cost(pos.notional)
        + if resting {
            costs.maker_cost(exit_notional)
        } else {
            costs.taker_cost(exit_notional)
        };
    LabTrade {
        strategy,
        short: pos.short,
        entry_time: pos.entry_time,
        exit_time: bar.close_time,
        entry_price: pos.entry_price,
        initial_stop: pos.initial_stop,
        exit_price,
        peak_gain: if pos.short {
            (pos.entry_price - pos.best) / pos.entry_price
        } else {
            (pos.best - pos.entry_price) / pos.entry_price
        },
        first_entry: pos.first_entry,
        adds: pos.adds,
        refused: pos.refused,
        held: pos.notional,
        ret: gross - fees - pos.funding + pos.realized,
        out_of_sample: pos.entry_time >= split_time,
        reason: "",
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Stats {
    trades: usize,
    win_rate: f64,
    /// Mean net return per trade, as a fraction of equity.
    expectancy: f64,
    profit_factor: f64,
    /// Trades taken one after another in exit order, compounding. Overlapping
    /// trades on different pairs make this optimistic; it ranks, it does not
    /// forecast.
    compounded: f64,
    max_drawdown: f64,
}

fn stats(trades: &[&LabTrade]) -> Stats {
    if trades.is_empty() {
        return Stats::default();
    }
    let mut ordered: Vec<&&LabTrade> = trades.iter().collect();
    ordered.sort_by_key(|t| t.exit_time);
    let wins = trades.iter().filter(|t| t.ret > 0.0).count();
    let gains: f64 = trades.iter().filter(|t| t.ret > 0.0).map(|t| t.ret).sum();
    let losses: f64 = -trades
        .iter()
        .filter(|t| t.ret < 0.0)
        .map(|t| t.ret)
        .sum::<f64>();
    let (mut equity, mut peak, mut max_dd) = (1.0_f64, 1.0_f64, 0.0_f64);
    for t in ordered {
        equity *= 1.0 + t.ret;
        peak = peak.max(equity);
        max_dd = max_dd.max((peak - equity) / peak);
    }
    Stats {
        trades: trades.len(),
        win_rate: wins as f64 / trades.len() as f64,
        expectancy: trades.iter().map(|t| t.ret).sum::<f64>() / trades.len() as f64,
        profit_factor: if losses > 0.0 {
            gains / losses
        } else {
            f64::INFINITY
        },
        compounded: equity - 1.0,
        max_drawdown: max_dd,
    }
}

/// 5th-percentile compounded return over `MONTE_CARLO_TRADES` trades drawn
/// with replacement: a bad-luck run of the same edge.
fn monte_carlo_p5(returns: &[f64]) -> Option<f64> {
    if returns.len() < MIN_OOS_TRADES {
        return None;
    }
    let mut rng = StdRng::seed_from_u64(MONTE_CARLO_SEED);
    let mut outcomes: Vec<f64> = (0..MONTE_CARLO_RUNS)
        .map(|_| {
            (0..MONTE_CARLO_TRADES)
                .map(|_| 1.0 + returns[rng.gen_range(0..returns.len())])
                .product::<f64>()
                - 1.0
        })
        .collect();
    outcomes.sort_by(f64::total_cmp);
    Some(outcomes[MONTE_CARLO_RUNS / 20])
}

/// Picks a strategy only when its out-of-sample record clears every bar *and*
/// beats live out of sample. Otherwise the answer is to keep what runs.
fn recommend(rows: &[(StrategyKind, Stats, Stats)], live: StrategyKind) -> Option<StrategyKind> {
    let live_oos = rows
        .iter()
        .find(|r| r.0 == live)
        .map(|r| r.2)
        .unwrap_or_default();
    rows.iter()
        .filter(|(kind, is, oos)| {
            *kind != live
                && oos.trades >= MIN_OOS_TRADES
                && oos.profit_factor >= MIN_OOS_PROFIT_FACTOR
                && oos.expectancy > 0.0
                && is.trades >= MIN_OOS_TRADES
                && is.expectancy > 0.0
                && oos.expectancy > live_oos.expectancy
        })
        .max_by(|a, b| a.2.expectancy.total_cmp(&b.2.expectancy))
        .map(|r| r.0)
}

/// On futures there is no live strategy to beat: anything that clears every
/// bar, longs and shorts together, is a candidate, best first.
fn recommend_futures(rows: &[(StrategyKind, Stats, Stats)]) -> Option<StrategyKind> {
    rows.iter()
        .filter(|(_, is, oos)| {
            oos.trades >= MIN_OOS_TRADES
                && oos.profit_factor >= MIN_OOS_PROFIT_FACTOR
                && oos.expectancy > 0.0
                && is.trades >= MIN_OOS_TRADES
                && is.expectancy > 0.0
        })
        .max_by(|a, b| a.2.expectancy.total_cmp(&b.2.expectancy))
        .map(|r| r.0)
}

fn build_report(
    trades: &[LabTrade],
    live: StrategyKind,
    days: u64,
    config: &Config,
    venue: Venue,
) -> serde_json::Value {
    let rows: Vec<(StrategyKind, Stats, Stats)> = StrategyKind::ALL
        .into_iter()
        .map(|kind| {
            let of = |oos: bool| -> Vec<&LabTrade> {
                trades
                    .iter()
                    .filter(|t| t.strategy == kind && t.out_of_sample == oos)
                    .collect()
            };
            (kind, stats(&of(false)), stats(&of(true)))
        })
        .collect();

    let recommendation = if venue.futures {
        recommend_futures(&rows).map(|kind| format!("futures:{}", kind.name()))
    } else {
        recommend(&rows, live).map(|kind| format!("switch:{}", kind.name()))
    };
    let as_json = |s: &Stats| {
        json!({
            "trades": s.trades,
            "win_rate": round(s.win_rate),
            "expectancy_pct": round(s.expectancy * 100.0),
            "profit_factor": if s.profit_factor.is_finite() { round(s.profit_factor) } else { 999.0 },
            "compounded_pct": round(s.compounded * 100.0),
            "max_drawdown_pct": round(s.max_drawdown * 100.0),
        })
    };
    let strategies: Vec<serde_json::Value> = rows
        .iter()
        .map(|(kind, is, oos)| {
            let oos_returns: Vec<f64> = trades
                .iter()
                .filter(|t| t.strategy == *kind && t.out_of_sample)
                .map(|t| t.ret)
                .collect();
            let mut row = json!({
                "name": kind.name(),
                "live": *kind == live,
                "in_sample": as_json(is),
                "out_of_sample": as_json(oos),
                "mc_p5_100_trades_pct": monte_carlo_p5(&oos_returns).map(|v| round(v * 100.0)),
            });
            if venue.futures {
                let side = |short: bool| -> Vec<&LabTrade> {
                    trades
                        .iter()
                        .filter(|t| t.strategy == *kind && t.out_of_sample && t.short == short)
                        .collect()
                };
                row["out_of_sample_long"] = as_json(&stats(&side(false)));
                row["out_of_sample_short"] = as_json(&stats(&side(true)));
            }
            row
        })
        .collect();

    json!({
        "days": days,
        "trend_interval": config.trend_interval,
        "signal_interval": config.signal_interval,
        "pairs": config.trading_pairs,
        "risk_per_trade_pct": round(config.risk_per_trade * 100.0),
        "market": venue.name(),
        "leverage": venue.leverage,
        "live": live.name(),
        "strategies": strategies,
        "recommendation": recommendation.unwrap_or_else(|| "keep".to_string()),
    })
}

/// ATR buffers swept by the lab: how far price must fall below EMA50 to exit,
/// and rise above it to enter. Only `trend_pullback` reads them.
const EXIT_BUFFERS_ATR: [f64; 4] = [0.0, 0.5, 1.0, 1.5];
const ENTRY_BUFFERS_ATR: [f64; 3] = [0.0, 0.25, 0.5];

#[derive(Debug, Clone, Copy, PartialEq)]
struct GridRow {
    entry_buffer_atr: f64,
    exit_buffer_atr: f64,
    in_sample: Stats,
    out_of_sample: Stats,
}

/// Replay `trend_pullback` on every pair under each buffer pair, everything
/// else (venue, trailing stop, costs, risk) as configured. On futures that is
/// both sides together.
fn buffer_grid(
    feeds: &[Feed],
    risk_per_trade: f64,
    costs: &CostModel,
    params: &StrategyParams,
    venue: Venue,
) -> Vec<GridRow> {
    let mut rows = Vec::new();
    // Research: `LAB_NO_GRID=1` skips the buffer grid (trend_pullback only).
    if std::env::var("LAB_NO_GRID").is_ok_and(|v| v.trim() == "1") {
        return rows;
    }
    for exit in EXIT_BUFFERS_ATR {
        for entry in ENTRY_BUFFERS_ATR {
            let p = StrategyParams {
                entry_buffer_atr: entry,
                exit_buffer_atr: exit,
                ..*params
            };
            let trades: Vec<LabTrade> = feeds
                .iter()
                .flat_map(|feed| {
                    simulate(
                        feed,
                        risk_per_trade,
                        costs,
                        &p,
                        venue,
                        &[StrategyKind::TrendPullback],
                    )
                })
                .collect();
            let of = |oos: bool| -> Vec<&LabTrade> {
                trades.iter().filter(|t| t.out_of_sample == oos).collect()
            };
            rows.push(GridRow {
                entry_buffer_atr: entry,
                exit_buffer_atr: exit,
                in_sample: stats(&of(false)),
                out_of_sample: stats(&of(true)),
            });
        }
    }
    rows
}

/// The buffer pair to make the default, if any: the best out-of-sample
/// expectancy among rows that clear the same bars a strategy switch must, and
/// only if it beats the buffers running now. `None` means keep them.
fn pick_buffers(rows: &[GridRow], current: &StrategyParams) -> Option<GridRow> {
    let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let current_oos = rows
        .iter()
        .find(|r| {
            same(r.entry_buffer_atr, current.entry_buffer_atr)
                && same(r.exit_buffer_atr, current.exit_buffer_atr)
        })
        .map(|r| r.out_of_sample.expectancy)
        .unwrap_or(0.0);
    rows.iter()
        .filter(|r| {
            r.out_of_sample.trades >= MIN_OOS_TRADES
                && r.out_of_sample.profit_factor >= MIN_OOS_PROFIT_FACTOR
                && r.out_of_sample.expectancy > 0.0
                && r.in_sample.trades >= MIN_OOS_TRADES
                && r.in_sample.expectancy > 0.0
                && r.out_of_sample.expectancy > current_oos
        })
        .max_by(|a, b| {
            a.out_of_sample
                .expectancy
                .total_cmp(&b.out_of_sample.expectancy)
        })
        .copied()
}

fn buffer_grid_json(rows: &[GridRow], current: &StrategyParams) -> serde_json::Value {
    let as_json = |s: &Stats| {
        json!({
            "trades": s.trades,
            "win_rate": round(s.win_rate),
            "expectancy_pct": round(s.expectancy * 100.0),
            "profit_factor": if s.profit_factor.is_finite() { round(s.profit_factor) } else { 999.0 },
            "compounded_pct": round(s.compounded * 100.0),
            "max_drawdown_pct": round(s.max_drawdown * 100.0),
        })
    };
    let rows_json: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            json!({
                "entry_buffer_atr": r.entry_buffer_atr,
                "exit_buffer_atr": r.exit_buffer_atr,
                "in_sample": as_json(&r.in_sample),
                "out_of_sample": as_json(&r.out_of_sample),
            })
        })
        .collect();
    json!({
        "current": {
            "entry_buffer_atr": current.entry_buffer_atr,
            "exit_buffer_atr": current.exit_buffer_atr,
        },
        "rows": rows_json,
        "recommendation": match pick_buffers(rows, current) {
            Some(r) => json!({
                "entry_buffer_atr": r.entry_buffer_atr,
                "exit_buffer_atr": r.exit_buffer_atr,
            }),
            None => json!("keep"),
        },
    })
}

fn print_buffer_grid(grid: &serde_json::Value) {
    info!("trend_pullback buffers | OOS trades | win%  | exp%/trade | PF    | maxDD% | IS trades | IS exp%");
    for r in grid["rows"].as_array().into_iter().flatten() {
        let oos = &r["out_of_sample"];
        info!(
            "entry {:<4} exit {:<4}  | {:>10} | {:>5} | {:>10} | {:>5} | {:>6} | {:>9} | {}",
            r["entry_buffer_atr"],
            r["exit_buffer_atr"],
            oos["trades"],
            oos["win_rate"],
            oos["expectancy_pct"],
            oos["profit_factor"],
            oos["max_drawdown_pct"],
            r["in_sample"]["trades"],
            r["in_sample"]["expectancy_pct"],
        );
    }
    info!("buffer recommendation: {}", grid["recommendation"]);
}

fn print_table(report: &serde_json::Value) {
    info!(
        "market: {} (leverage {})",
        report["market"].as_str().unwrap_or("?"),
        report["leverage"]
    );
    info!("strategy          | OOS trades | win%  | exp%/trade | PF    | maxDD% | IS exp%");
    for s in report["strategies"].as_array().into_iter().flatten() {
        let oos = &s["out_of_sample"];
        info!(
            "{:<17} | {:>10} | {:>5} | {:>10} | {:>5} | {:>6} | {}",
            format!(
                "{}{}",
                s["name"].as_str().unwrap_or("?"),
                if s["live"] == true { "*" } else { "" }
            ),
            oos["trades"],
            oos["win_rate"],
            oos["expectancy_pct"],
            oos["profit_factor"],
            oos["max_drawdown_pct"],
            s["in_sample"]["expectancy_pct"],
        );
        for (label, side) in [
            ("  long", &s["out_of_sample_long"]),
            ("  short", &s["out_of_sample_short"]),
        ] {
            if side.is_object() {
                info!(
                    "{label:<17} | {:>10} | {:>5} | {:>10} | {:>5} | {:>6} |",
                    side["trades"],
                    side["win_rate"],
                    side["expectancy_pct"],
                    side["profit_factor"],
                    side["max_drawdown_pct"],
                );
            }
        }
    }
    info!("recommendation: {}", report["recommendation"]);
}

fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(u64::MAX, |d| d.as_millis() as u64)
}

/// Binance interval notation to milliseconds.
fn interval_ms(interval: &str) -> Option<u64> {
    let (n, unit) = interval.split_at(interval.len().checked_sub(1)?);
    let n: u64 = n.parse().ok()?;
    let unit_ms = match unit {
        "m" => 60_000,
        "h" => 3_600_000,
        "d" => 86_400_000,
        "w" => 604_800_000,
        _ => return None,
    };
    Some(n * unit_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candle(open_time: u64, len: u64, close: f64) -> Candle {
        Candle {
            open_time,
            open: close,
            high: close * 1.002,
            low: close * 0.998,
            close,
            volume: 1.0,
            close_time: open_time + len - 1,
        }
    }

    fn trade(strategy: StrategyKind, ret: f64, oos: bool, t: u64) -> LabTrade {
        LabTrade {
            strategy,
            short: false,
            entry_time: t,
            exit_time: t + 1,
            entry_price: 0.0,
            initial_stop: 0.0,
            exit_price: 0.0,
            peak_gain: 0.0,
            first_entry: 0.0,
            adds: 0,
            refused: 0,
            held: 0.0,
            ret,
            out_of_sample: oos,
            reason: "",
        }
    }

    #[test]
    fn intervals_convert_to_milliseconds() {
        assert_eq!(interval_ms("15m"), Some(900_000));
        assert_eq!(interval_ms("4h"), Some(14_400_000));
        assert_eq!(interval_ms("1d"), Some(86_400_000));
        assert_eq!(interval_ms("x"), None);
    }

    #[test]
    fn stats_measure_expectancy_profit_factor_and_drawdown() {
        let t: Vec<LabTrade> = vec![
            trade(StrategyKind::Breakout, 0.10, true, 1),
            trade(StrategyKind::Breakout, -0.05, true, 2),
            trade(StrategyKind::Breakout, 0.02, true, 3),
        ];
        let refs: Vec<&LabTrade> = t.iter().collect();
        let s = stats(&refs);
        assert_eq!(s.trades, 3);
        assert!((s.expectancy - 0.07 / 3.0).abs() < 1e-12);
        assert!((s.profit_factor - 0.12 / 0.05).abs() < 1e-12);
        // Peak 1.10, trough 1.045: a 5% drawdown.
        assert!((s.max_drawdown - 0.05).abs() < 1e-12);
    }

    #[test]
    fn nothing_is_recommended_on_too_few_trades() {
        let strong = Stats {
            trades: MIN_OOS_TRADES - 1,
            expectancy: 0.05,
            profit_factor: 3.0,
            ..Default::default()
        };
        let rows = [
            (
                StrategyKind::TrendPullback,
                Stats::default(),
                Stats::default(),
            ),
            (StrategyKind::Breakout, strong, strong),
        ];
        assert_eq!(recommend(&rows, StrategyKind::TrendPullback), None);
    }

    #[test]
    fn a_strategy_that_beats_live_out_of_sample_is_recommended() {
        let good = Stats {
            trades: 40,
            expectancy: 0.004,
            profit_factor: 1.4,
            ..Default::default()
        };
        let weak = Stats {
            trades: 40,
            expectancy: 0.001,
            profit_factor: 1.05,
            ..Default::default()
        };
        let rows = [
            (StrategyKind::TrendPullback, weak, weak),
            (StrategyKind::Breakout, good, good),
            (StrategyKind::MeanReversion, weak, weak),
        ];
        assert_eq!(
            recommend(&rows, StrategyKind::TrendPullback),
            Some(StrategyKind::Breakout)
        );
    }

    #[test]
    fn an_in_sample_loser_is_never_recommended() {
        // Good recent numbers on a strategy that lost money before are luck.
        let oos = Stats {
            trades: 40,
            expectancy: 0.01,
            profit_factor: 2.0,
            ..Default::default()
        };
        let is = Stats {
            expectancy: -0.002,
            ..oos
        };
        let rows = [
            (
                StrategyKind::TrendPullback,
                Stats::default(),
                Stats::default(),
            ),
            (StrategyKind::MeanReversion, is, oos),
        ];
        assert_eq!(recommend(&rows, StrategyKind::TrendPullback), None);
    }

    #[test]
    fn simulate_trades_after_warmup_and_books_finite_returns() {
        // A rising trend series, then signal bars that keep making new highs
        // and pulling back: breakouts enter, pullbacks exit.
        let trend: Vec<Candle> = (0..260)
            .map(|i| candle(i * 14_400_000, 14_400_000, 100.0 + i as f64 * 0.1))
            .collect();
        let start = 210 * 14_400_000;
        let signal: Vec<Candle> = (0..2_000)
            .map(|i| {
                let x = i as f64;
                let close = 140.0 + 5.0 * (x * 0.03).sin() + x * 0.002;
                // Tight bars, so a rising close clears the prior highs.
                Candle {
                    high: close + 0.01,
                    low: close - 0.01,
                    ..candle(start + i * 900_000, 900_000, close)
                }
            })
            .collect();
        let warmup_end = signal[34].close_time;
        let feed = Feed {
            hour: Vec::new(),
        path: Vec::new(),
            trend,
            signal,
            funding: Vec::new(),
        };
        let trades = simulate(
            &feed,
            0.10,
            &CostModel::default(),
            &StrategyParams::default(),
            Venue::SPOT,
            &StrategyKind::ALL,
        );
        assert!(
            trades.iter().any(|t| t.strategy == StrategyKind::Breakout),
            "fixture must exercise the simulator"
        );
        for t in &trades {
            assert!(t.exit_time > warmup_end, "traded during warmup");
            assert!(t.ret.is_finite());
            assert!(t.ret.abs() < MAX_NOTIONAL_FRACTION);
            assert!(!t.short, "spot never shorts");
        }
    }

    /// The mirror of the fixture above: a falling trend, and signal bars that
    /// keep making new lows and bouncing.
    fn falling_feed() -> Feed {
        let trend: Vec<Candle> = (0..260)
            .map(|i| candle(i * 14_400_000, 14_400_000, 200.0 - i as f64 * 0.1))
            .collect();
        let start = 210 * 14_400_000;
        let signal: Vec<Candle> = (0..2_000)
            .map(|i| {
                let x = i as f64;
                let close = 160.0 + 5.0 * (x * 0.03).sin() - x * 0.002;
                Candle {
                    high: close + 0.01,
                    low: close - 0.01,
                    ..candle(start + i * 900_000, 900_000, close)
                }
            })
            .collect();
        let funding = (0..200)
            .map(|i| (start + i * FUNDING_INTERVAL_MS, 0.0001))
            .collect();
        Feed {
            hour: Vec::new(),
        path: Vec::new(),
            trend,
            signal,
            funding,
        }
    }

    fn futures(leverage: f64) -> Venue {
        Venue {
            futures: true,
            leverage,
            funding_max: None,
        }
    }

    #[test]
    fn futures_targets_pay_taker_and_slippage() {
        let costs = CostModel::futures_from_env();
        let long = open_trade();
        // Spot: the OCO target rests and fills at its limit as a maker.
        assert_eq!(
            venue_fill(&long, 110.0, true, Venue::SPOT, &costs),
            (110.0, true)
        );
        // Futures: a market fill below the trigger for a long, above for a short.
        let (fill, resting) = venue_fill(&long, 110.0, true, futures(3.0), &costs);
        assert!(!resting && fill < 110.0);
        let (fill, _) = venue_fill(&open_short(), 90.0, true, futures(3.0), &costs);
        assert!(fill > 90.0);
        // Stops were already priced as takers and are left alone.
        assert_eq!(
            venue_fill(&long, 95.0, false, futures(3.0), &costs),
            (95.0, false)
        );
    }

    #[test]
    fn futures_short_a_falling_market_and_spot_does_not() {
        let feed = falling_feed();
        let run = |venue| {
            simulate(
                &feed,
                0.10,
                &CostModel::futures_from_env(),
                &StrategyParams::default(),
                venue,
                &StrategyKind::ALL,
            )
        };
        let shorts: Vec<LabTrade> = run(futures(3.0)).into_iter().filter(|t| t.short).collect();
        assert!(
            shorts.iter().any(|t| t.strategy == StrategyKind::Breakout),
            "fixture must exercise the short side"
        );
        assert!(shorts.iter().all(|t| t.ret.is_finite()));
        assert!(run(Venue::SPOT).iter().all(|t| !t.short));
    }

    #[test]
    fn longs_pay_positive_funding_and_shorts_receive_it() {
        let mut open = vec![
            Some(open_trade()),
            Some(OpenTrade {
                short: true,
                ..open_trade()
            }),
            None,
        ];
        // 0.01% on half of equity, marked 10% higher: 0.0055% of equity.
        accrue_funding(&mut open, 0.0001, 110.0);
        let paid = |i: usize| open[i].map(|p| p.funding).unwrap();
        assert!((paid(0) - 0.000_055).abs() < 1e-12);
        assert!((paid(1) + 0.000_055).abs() < 1e-12);

        let bar = range(100.0, 99.0, 101.0);
        let free = CostModel::frictionless();
        let pos = open[0].unwrap();
        let t = close(StrategyKind::Breakout, &pos, 100.0, false, &bar, 0, &free);
        assert!(
            (t.ret + 0.000_055).abs() < 1e-12,
            "funding comes off the return"
        );
    }

    #[test]
    fn missing_recent_funding_is_estimated_from_the_latest_rates() {
        let mut funding = vec![(0, 0.0001), (FUNDING_INTERVAL_MS, 0.0003)];
        extend_funding(&mut funding, 3 * FUNDING_INTERVAL_MS + 5);
        assert_eq!(funding.len(), 4);
        for (i, (t, rate)) in funding[2..].iter().enumerate() {
            assert_eq!(*t, (i as u64 + 2) * FUNDING_INTERVAL_MS);
            assert!((rate - 0.0002).abs() < 1e-12);
        }

        let mut none: Vec<(u64, f64)> = Vec::new();
        extend_funding(&mut none, FUNDING_INTERVAL_MS * 10);
        assert!(none.is_empty(), "nothing to estimate from");
    }

    #[test]
    fn leverage_caps_notional_and_sets_the_liquidation_price() {
        let bar = range(100.0, 99.0, 101.0);
        // A 0.5% stop at 1% risk wants 2x equity: spot caps at 0.95, 3x at 2.85.
        let spot = open_position(false, 100.0, 99.5, 1.0, &bar, 0.01, Venue::SPOT).unwrap();
        assert!((spot.notional - 0.95).abs() < 1e-12);
        assert_eq!(spot.liquidation, None);
        let lev = open_position(false, 100.0, 99.5, 1.0, &bar, 0.01, futures(3.0)).unwrap();
        assert!((lev.notional - 2.0).abs() < 1e-12);
        // 1/3 away less maintenance margin.
        let liq = lev.liquidation.unwrap();
        assert!((liq - 100.0 * (1.0 - 1.0 / 3.0 + MAINT_MARGIN)).abs() < 1e-9);

        let short = open_position(true, 100.0, 102.0, 1.0, &bar, 0.01, futures(3.0)).unwrap();
        assert!((short.target - 96.0).abs() < 1e-12, "2R below a short");
        assert!(short.liquidation.unwrap() > 102.0);
    }

    #[test]
    fn a_stop_beyond_liquidation_is_not_taken() {
        let bar = range(100.0, 99.0, 101.0);
        // At 3x a long liquidates near 67: a stop at 60 would never be reached.
        assert!(open_position(false, 100.0, 60.0, 1.0, &bar, 0.01, futures(3.0)).is_none());
        assert!(open_position(true, 100.0, 140.0, 1.0, &bar, 0.01, futures(3.0)).is_none());
        // Wrong-side stops are rejected on either side.
        assert!(open_position(true, 100.0, 99.0, 1.0, &bar, 0.01, futures(3.0)).is_none());
        assert!(open_position(false, 100.0, 60.0, 1.0, &bar, 0.01, Venue::SPOT).is_some());
    }

    fn open_trade() -> OpenTrade {
        OpenTrade {
            short: false,
            entry_time: 0,
            entry_price: 100.0,
            stop: 95.0,
            initial_stop: 95.0,
            target: 110.0,
            notional: 0.5,
            extreme: 100.0,
            best: 100.0,
            pending: None,
            atr_at_entry: 2.0,
            funding: 0.0,
            liquidation: None,
            realized: 0.0,
            partial_done: false,
            locked: false,
            first_entry: 100.0,
            full_notional: 0.0,
            adds: 0,
            refused: 0,
        }
    }

    #[test]
    fn half_comes_off_at_2r_and_the_rest_trails() {
        let free = CostModel::frictionless();
        let p = StrategyParams {
            trailing_stop_atr: 3.0,
            partial_tp_share: 0.5,
            ..StrategyParams::default()
        };
        let mut long = open_trade();
        // The bar reaches the 110 target: half is sold there, +10 % on 0.25.
        let bar = Candle {
            open_time: 0,
            open: 105.0,
            high: 111.0,
            low: 104.0,
            close: 110.0,
            volume: 1.0,
            close_time: 1,
        };
        take_partial(&mut long, &bar, &p, futures(5.0), &free);
        assert!(long.partial_done);
        assert!((long.notional - 0.25).abs() < 1e-12);
        assert!((long.realized - 0.025).abs() < 1e-12);
        // Only once.
        take_partial(&mut long, &bar, &p, futures(5.0), &free);
        assert!((long.notional - 0.25).abs() < 1e-12);
        // Closing the rest at 120 adds +5 % (0.25 x 20 %).
        let t = close(StrategyKind::Breakout, &long, 120.0, false, &bar, 10, &free);
        assert!((t.ret - 0.075).abs() < 1e-12, "{}", t.ret);
        // Off without the trailing stop.
        let mut plain = open_trade();
        let fixed = StrategyParams {
            partial_tp_share: 0.5,
            ..StrategyParams::default()
        };
        take_partial(&mut plain, &bar, &fixed, futures(5.0), &free);
        assert!(!plain.partial_done);
    }

    #[test]
    fn the_lock_rule_banks_half_once_at_an_rsi_extreme_in_profit() {
        let free = CostModel::frictionless();
        let p = StrategyParams {
            lock_rsi: 15.0,
            lock_share: 0.5,
            ..StrategyParams::default()
        };
        let mut short = open_short();
        // RSI 20: not extreme enough.
        lock_on_extreme(&mut short, 20.0, 90.0, &p, &free);
        assert!(!short.locked);
        // In loss at RSI 10: nothing to lock.
        lock_on_extreme(&mut short, 10.0, 101.0, &p, &free);
        assert!(!short.locked);
        // RSI 10 and 10 % in profit: half banked, +10 % on 0.25.
        lock_on_extreme(&mut short, 10.0, 90.0, &p, &free);
        assert!(short.locked);
        assert!((short.notional - 0.25).abs() < 1e-12);
        assert!((short.realized - 0.025).abs() < 1e-12);
        // Once only.
        lock_on_extreme(&mut short, 5.0, 80.0, &p, &free);
        assert!((short.notional - 0.25).abs() < 1e-12);
    }

    fn open_short() -> OpenTrade {
        OpenTrade {
            short: true,
            stop: 105.0,
            target: 90.0,
            ..open_trade()
        }
    }

    #[test]
    fn a_short_stops_above_and_takes_profit_below() {
        let free = CostModel::frictionless();
        let p = StrategyParams::default();
        let short = open_short();
        // Touches both: the stop wins.
        assert_eq!(
            exit_on_bar(&short, &range(100.0, 89.0, 106.0), &p, &free),
            Some((105.0, false))
        );
        // Gaps up through the stop: fills at the open.
        assert_eq!(
            exit_on_bar(&short, &range(108.0, 107.0, 109.0), &p, &free),
            Some((108.0, false))
        );
        // Target is a resting order.
        assert_eq!(
            exit_on_bar(&short, &range(95.0, 89.5, 96.0), &p, &free),
            Some((90.0, true))
        );
        assert_eq!(
            exit_on_bar(&short, &range(100.0, 95.0, 104.0), &p, &free),
            None
        );
    }

    #[test]
    fn a_short_trails_down_from_its_lowest_low() {
        let free = CostModel::frictionless();
        let params = StrategyParams {
            trailing_stop_atr: 2.0,
            ..Default::default()
        };
        let mut short = open_short();
        short.extreme = 92.0;
        // Stop trails to 92 + 4 = 96.
        assert_eq!(
            exit_on_bar(&short, &range(95.0, 94.0, 96.5), &params, &free),
            Some((96.0, false))
        );
    }

    #[test]
    fn a_gap_past_liquidation_loses_only_the_margin() {
        let free = CostModel::frictionless();
        let p = StrategyParams::default();
        let long = OpenTrade {
            liquidation: Some(70.0),
            ..open_trade()
        };
        assert_eq!(
            exit_on_bar(&long, &range(60.0, 55.0, 61.0), &p, &free),
            Some((70.0, false))
        );
        let short = OpenTrade {
            liquidation: Some(130.0),
            ..open_short()
        };
        assert_eq!(
            exit_on_bar(&short, &range(140.0, 139.0, 141.0), &p, &free),
            Some((130.0, false))
        );
    }

    #[test]
    fn a_short_profits_when_price_falls() {
        let bar = range(90.0, 89.0, 91.0);
        let t = close(
            StrategyKind::Breakout,
            &open_short(),
            90.0,
            true,
            &bar,
            0,
            &CostModel::frictionless(),
        );
        // Half of equity short, price -10%: +5%.
        assert!((t.ret - 0.05).abs() < 1e-12);
        assert!(t.short);
    }

    #[test]
    fn futures_recommend_anything_that_clears_every_bar() {
        let good = Stats {
            trades: 40,
            expectancy: 0.003,
            profit_factor: 1.3,
            ..Default::default()
        };
        let losing = Stats {
            expectancy: -0.001,
            profit_factor: 0.8,
            ..good
        };
        let rows = [
            (StrategyKind::TrendPullback, good, good),
            (StrategyKind::Breakout, losing, losing),
        ];
        // The live strategy itself qualifies: on futures nothing runs yet.
        assert_eq!(recommend_futures(&rows), Some(StrategyKind::TrendPullback));
        assert_eq!(recommend_futures(&rows[1..]), None);
    }

    fn range(open: f64, low: f64, high: f64) -> Candle {
        Candle {
            open_time: 0,
            open,
            high,
            low,
            close: open,
            volume: 1.0,
            close_time: 1,
        }
    }

    #[test]
    fn a_bar_touching_both_levels_is_a_stop() {
        let free = CostModel::frictionless();
        let hit = exit_on_bar(
            &open_trade(),
            &range(100.0, 94.0, 111.0),
            &Default::default(),
            &free,
        );
        assert_eq!(hit, Some((95.0, false)));
    }

    #[test]
    fn a_gap_through_the_stop_fills_at_the_open() {
        let free = CostModel::frictionless();
        let hit = exit_on_bar(
            &open_trade(),
            &range(90.0, 89.0, 91.0),
            &Default::default(),
            &free,
        );
        assert_eq!(hit, Some((90.0, false)));
    }

    #[test]
    fn a_trailing_stop_replaces_the_target() {
        let free = CostModel::frictionless();
        let params = StrategyParams {
            trailing_stop_atr: 2.0,
            ..Default::default()
        };
        let mut pos = open_trade();
        // Past the 2R target, but trailing: no exit.
        assert_eq!(
            exit_on_bar(&pos, &range(105.0, 104.0, 112.0), &params, &free),
            None
        );
        // After the high reaches 112 the stop trails to 108.
        pos.extreme = 112.0;
        let hit = exit_on_bar(&pos, &range(109.0, 107.0, 109.5), &params, &free);
        assert_eq!(hit, Some((108.0, false)));
    }

    #[test]
    fn fees_and_slippage_reduce_the_booked_return() {
        let pos = open_trade();
        let bar = range(110.0, 109.0, 111.0);
        let free = close(
            StrategyKind::Breakout,
            &pos,
            110.0,
            true,
            &bar,
            0,
            &CostModel::frictionless(),
        );
        // 50% of equity, +10%: +5% before costs.
        assert!((free.ret - 0.05).abs() < 1e-12);
        let costed = close(
            StrategyKind::Breakout,
            &pos,
            110.0,
            true,
            &bar,
            0,
            &CostModel::default(),
        );
        assert!(costed.ret < free.ret);
        assert!(
            costed.out_of_sample,
            "entry at the split boundary counts as out of sample"
        );
    }

    fn row(entry: f64, exit: f64, oos_trades: usize, is_exp: f64, oos_exp: f64) -> GridRow {
        let s = |trades, expectancy| Stats {
            trades,
            expectancy,
            profit_factor: if expectancy > 0.0 { 1.5 } else { 0.8 },
            ..Default::default()
        };
        GridRow {
            entry_buffer_atr: entry,
            exit_buffer_atr: exit,
            in_sample: s(40, is_exp),
            out_of_sample: s(oos_trades, oos_exp),
        }
    }

    #[test]
    fn the_best_qualifying_buffers_win_out_of_sample() {
        let rows = [
            row(0.0, 0.0, 40, 0.001, 0.001),
            row(0.25, 1.0, 40, 0.002, 0.004),
            row(0.5, 1.5, 40, 0.003, 0.003),
        ];
        let pick = pick_buffers(&rows, &StrategyParams::default()).unwrap();
        assert_eq!((pick.entry_buffer_atr, pick.exit_buffer_atr), (0.25, 1.0));
    }

    #[test]
    fn buffers_are_not_changed_on_thin_or_in_sample_losing_evidence() {
        let rows = [
            row(0.0, 0.0, 40, 0.001, 0.001),
            // Best out of sample, but too few trades to mean anything.
            row(0.25, 1.0, MIN_OOS_TRADES - 1, 0.002, 0.010),
            // Lost money in sample: a good recent run is luck.
            row(0.5, 1.5, 40, -0.001, 0.008),
        ];
        assert_eq!(pick_buffers(&rows, &StrategyParams::default()), None);
    }

    #[test]
    fn buffers_that_do_not_beat_the_current_ones_are_kept() {
        let rows = [
            row(0.0, 0.0, 40, 0.002, 0.003),
            row(0.25, 1.0, 40, 0.004, 0.005),
        ];
        let current = StrategyParams {
            entry_buffer_atr: 0.25,
            exit_buffer_atr: 1.0,
            ..Default::default()
        };
        assert_eq!(pick_buffers(&rows, &current), None);
    }

    #[test]
    fn the_grid_covers_every_buffer_pair() {
        let rows = buffer_grid(
            &[],
            0.01,
            &CostModel::default(),
            &StrategyParams::default(),
            Venue::SPOT,
        );
        assert_eq!(rows.len(), EXIT_BUFFERS_ATR.len() * ENTRY_BUFFERS_ATR.len());
        assert!(rows.iter().all(|r| r.out_of_sample.trades == 0));
        let json = buffer_grid_json(&rows, &StrategyParams::default());
        assert_eq!(json["recommendation"], "keep");
        assert_eq!(json["rows"].as_array().map(Vec::len), Some(12));
    }

    #[test]
    fn monte_carlo_is_reproducible_and_needs_enough_trades() {
        assert_eq!(monte_carlo_p5(&[0.01; MIN_OOS_TRADES - 1]), None);
        let returns: Vec<f64> = (0..60)
            .map(|i| if i % 3 == 0 { -0.02 } else { 0.015 })
            .collect();
        assert_eq!(monte_carlo_p5(&returns), monte_carlo_p5(&returns));
    }

    /// A random walk on 4h bars with the matching daily candles: enough
    /// swings for every strategy to trade both sides.
    fn walk_feed(seed: u64, days: u64) -> Feed {
        const H4: u64 = 14_400_000;
        let mut rng = StdRng::seed_from_u64(seed);
        let mut price = 100.0_f64;
        let mut bars = Vec::new();
        for i in 0..days * 6 {
            let open = price;
            price *= 1.0 + rng.gen_range(-0.03..0.0305);
            let wick = price.max(open) * rng.gen_range(0.0..0.01);
            bars.push(Candle {
                open_time: i * H4,
                open,
                high: price.max(open) + wick,
                low: price.min(open) - wick,
                close: price,
                volume: 1.0,
                close_time: (i + 1) * H4 - 1,
            });
        }
        let trend = bars
            .chunks(6)
            .map(|d| Candle {
                open_time: d[0].open_time,
                open: d[0].open,
                high: d.iter().map(|c| c.high).fold(f64::MIN, f64::max),
                low: d.iter().map(|c| c.low).fold(f64::MAX, f64::min),
                close: d[5].close,
                volume: 6.0,
                close_time: d[5].close_time,
            })
            .collect();
        let start = 205 * 6;
        let signal = bars[start as usize..].to_vec();
        let funding = (0..days * 3)
            .map(|i| (i * FUNDING_INTERVAL_MS, rng.gen_range(-0.0006..0.0006)))
            .collect();
        Feed {
            hour: Vec::new(),
        path: Vec::new(),
            trend,
            signal,
            funding,
        }
    }

    /// Freqtrade's lookahead check, for the lab: replaying only the history
    /// up to a cut-off must give exactly the trades the full replay closed
    /// before it. A strategy that peeks at later candles fails this.
    #[test]
    fn replays_do_not_look_ahead() {
        let costs = CostModel::futures_from_env();
        let params = StrategyParams::default();
        for seed in 1..=4 {
            let full = walk_feed(seed, 700);
            let all = simulate(
                &full,
                0.02,
                &costs,
                &params,
                futures(5.0),
                &StrategyKind::ALL,
            );
            assert!(all.len() > 20, "seed {seed}: only {} trades", all.len());
            for cut in [400usize, 900, 1_600] {
                let cutoff = full.signal[cut].close_time;
                let part = Feed {
                    hour: Vec::new(),
        path: Vec::new(),
                    trend: full
                        .trend
                        .iter()
                        .filter(|c| c.open_time <= cutoff)
                        .cloned()
                        .collect(),
                    signal: full.signal[..=cut].to_vec(),
                    funding: full.funding.clone(),
                };
                let early = simulate(
                    &part,
                    0.02,
                    &costs,
                    &params,
                    futures(5.0),
                    &StrategyKind::ALL,
                );
                let key = |t: &LabTrade| (t.strategy.name(), t.short, t.exit_time, t.ret.to_bits());
                let want: Vec<_> = all
                    .iter()
                    .filter(|t| t.exit_time < cutoff)
                    .map(key)
                    .collect();
                let got: Vec<_> = early
                    .iter()
                    .filter(|t| t.exit_time < cutoff)
                    .map(key)
                    .collect();
                assert_eq!(got, want, "seed {seed}, cut at bar {cut}");
            }
        }
    }

    #[test]
    fn the_funding_filter_blocks_entries_against_crowded_funding() {
        let open = futures(5.0);
        let filtered = Venue {
            funding_max: Some(0.0003),
            ..open
        };
        assert!(open.funding_allows(false, Some(0.01)));
        assert!(!filtered.funding_allows(false, Some(0.0005)));
        assert!(filtered.funding_allows(false, Some(0.0003)));
        assert!(!filtered.funding_allows(true, Some(-0.0005)));
        assert!(filtered.funding_allows(true, Some(0.0005)));
        assert!(filtered.funding_allows(false, None));
        // And it only ever removes trades.
        let costs = CostModel::futures_from_env();
        let params = StrategyParams::default();
        let feed = walk_feed(7, 700);
        let all = simulate(&feed, 0.02, &costs, &params, open, &StrategyKind::ALL);
        let fewer = simulate(&feed, 0.02, &costs, &params, filtered, &StrategyKind::ALL);
        assert!(fewer.len() < all.len(), "{} vs {}", fewer.len(), all.len());
    }
}
