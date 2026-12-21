//! Live trading on Binance USDⓈ-M perpetuals: long and short, one-way mode.
//!
//! Runs as `MARKET=futures`. The exchange is the source of truth: every cycle
//! reads the open positions and conditional orders and acts on what is there,
//! so a restart loses nothing but the original target of an open trade.
//!
//! Decisions follow the lab: the strategy is evaluated on the last *closed*
//! signal candle, the short side is the strategy's mirror (`evaluate_short`),
//! and positions are sized from the stop, capped at `MAX_NOTIONAL_FRACTION` x
//! `LEVERAGE` of available margin. An entry is sized and stopped from the live
//! 1-minute price (the planned stop distance kept), and skipped when that price
//! has moved a full stop distance from the signal candle's close. Each entry
//! gets a mark-price stop and a 2R target, both closing the whole position. A position found without a stop
//! gets one at once; one found with its stop but no target gets the 2R target
//! back, as long as the stop still shows the original risk.
//!
//! With `TRAILING_STOP_ATR` set, entries get no target: the stop trails the
//! mark price at that many ATR (the strategy's trend ATR) and only ever
//! tightens, as in the lab. Not supported: hedge mode (the bot refuses to
//! start) and more than one position per pair.

use crate::config::Config;
use crate::exchange::binance_futures::{BinanceFuturesClient, PRODUCTION_URL};
use crate::exchange::binance_wallet::BinanceWalletClient;
use crate::exchange::WalletExchange;
use crate::exchange::{
    Candle, FuturesAccount, FuturesExchange, FuturesPosition, Side, SymbolFilters, TriggerKind,
    TriggerOrder,
};
use crate::notify::Notifier;
use crate::risk::{CashFlow, RiskManager};
use crate::strategies::{StrategyKind, REWARD_RISK};
use crate::strategy::{self, IndicatorSnapshot, ShortDecision, Signal, StrategyParams};
use crate::wallet::{self, Moved, Wallet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tokio::time::sleep;
use tracing::{debug, error, info, warn};

const DEFAULT_LEVERAGE: u32 = 3;
/// The owner's ceiling. Positions are still sized from RISK_PER_TRADE_PCT at
/// the stop, so leverage only matters when that sizing asks for more, and an
/// entry whose stop lies beyond the liquidation price is still skipped.
/// Binance caps some pairs lower; set_leverage then fails with a warning.
const MAX_LEVERAGE: u32 = 50;
/// Largest share of available margin x leverage one entry may use.
const MAX_NOTIONAL_FRACTION: f64 = 0.95;
/// Maintenance margin rate for the pre-trade liquidation estimate. Binance's
/// first tier is 0.4%; rounded up to err toward liquidating early.
const MAINT_MARGIN: f64 = 0.005;
/// A position found without a stop gets one `STOP_ATR` trend ATRs from mark
/// (the distance it was sized for), or this far from mark when no ATR is
/// available.
const EMERGENCY_STOP_FRACTION: f64 = 0.02;
/// ...and never farther than this share of the way to liquidation.
const EMERGENCY_STOP_LIQ_SHARE: f64 = 0.8;
/// Same windows the spot loop requests; one extra signal bar because the
/// forming one is dropped.
const TREND_LIMIT: u32 = 250;
const SIGNAL_LIMIT: u32 = 101;
/// Margin assets valued at one dollar when a transfer moves them.
const DOLLAR_ASSETS: [&str; 4] = ["USDC", "USDT", "FDUSD", "BNFCR"];

/// Waits between attempts at a call that must not be given up on: the stop
/// for a position just opened, and closing it again if that stop never goes
/// in. Binance's IP limit resets each minute, so the last retry lands after
/// it; the IP is shared with other Railway services, so their bursts count.
#[cfg(not(test))]
const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(50),
];
/// The same number of attempts with no waiting, so tests of a whole cycle
/// do not sleep.
#[cfg(test)]
const RETRY_DELAYS: [Duration; 3] = [Duration::ZERO; 3];
/// Starts the error for an open position that is left without a stop. The
/// cycle alerts the owner on it and never treats it as a rate limit, whatever
/// the venue said underneath: that pause is only safe while every stop holds.
const NO_STOP: &str = "NO STOP";
/// Rate-limited cycles in a row before Telegram hears about it. One is
/// someone else on the shared IP; an hour of them is worth knowing.
const RATE_LIMIT_ALERT_AFTER: u32 = 4;

/// Pairs whose open position has no target and cannot be given one, already
/// reported: said once, not every cycle. Cleared when the pair has a target
/// again or is flat.
static TARGET_GAP_REPORTED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Transfers in a non-dollar asset already warned about.
static WARNED_TRANSFERS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

const HEDGE_MODE_REFUSAL: &str =
    "the account is in hedge mode; switch USDⓈ-M futures to one-way mode";

pub struct FuturesSettings {
    pub base_url: String,
    pub leverage: u32,
}

impl FuturesSettings {
    /// `FUTURES_BASE_URL` (default production) and `LEVERAGE` (1-50, default 3).
    pub fn from_env() -> Self {
        let leverage = parse_leverage(std::env::var("LEVERAGE").ok().as_deref());
        Self {
            base_url: std::env::var("FUTURES_BASE_URL")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| PRODUCTION_URL.to_string()),
            leverage,
        }
    }
}

/// `LEVERAGE` as set, held to 1-`MAX_LEVERAGE`; the default when unset or
/// unreadable.
fn parse_leverage(value: Option<&str>) -> u32 {
    value
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(DEFAULT_LEVERAGE)
        .clamp(1, MAX_LEVERAGE)
}

pub async fn run(config: &Config) {
    let settings = FuturesSettings::from_env();
    let client = BinanceFuturesClient::new(&settings.base_url, &config.api_key, &config.api_secret);
    let notifier = Notifier::from_env();
    let params = StrategyParams::from_env();
    let kind = config.strategy;

    info!(
        "Tempest FUTURES starting | {} | {}x | pairs {:?} | strategy {} | trend {} | signal {}",
        settings.base_url,
        settings.leverage,
        config.trading_pairs,
        kind.name(),
        config.trend_interval,
        config.signal_interval
    );
    info!(
        "Initial stop {} x trend ATR (STOP_ATR; default {})",
        params.stop_atr,
        crate::strategy::DEFAULT_STOP_ATR
    );
    if let Some(raw) = crate::strategy::rejected_stop_atr() {
        warn!(
            "STOP_ATR={raw:?} is not a number in {:?}; using {}",
            crate::strategy::STOP_ATR_RANGE,
            params.stop_atr
        );
    }
    if params.trailing_stop_atr > 0.0 {
        info!(
            "Trailing stop {} x ATR; new entries get no fixed target",
            params.trailing_stop_atr
        );
    }

    if entries_paused() {
        warn!("PAUSE_ENTRIES=true: no new positions; open ones keep their stops and exits");
    }

    // The positions this bot opened itself; every other position on the
    // pairs is the owner's and only gets the watch services.
    let mut owned = Owned::load(crate::risk::state_dir_from_env().join(OWNED_FILE));
    if let Some(e) = owned.take_read_error() {
        ownership_alert(
            &notifier,
            &OWNED_UNREAD_ALERTED,
            &format!(
                "\u{1f6a8} Ownership record not read ({e}). Every position is treated as the \
                 owner's until it can be read."
            ),
        )
        .await;
    }
    let poll = Duration::from_secs(config.poll_interval_secs);
    let mut last_error = String::new();
    // Retried until it works: a network blip or a key still missing its
    // futures permission must not end the process. Hedge mode is the one
    // refusal that stands until someone changes the account.
    let equity = loop {
        match startup(&client, config, &settings).await {
            Ok((equity, report)) => {
                info!("{report}");
                notifier.send(&report).await;
                break equity;
            }
            Err(e) => {
                error!("Futures startup failed: {e}");
                if e != last_error {
                    notifier
                        .send(&format!("\u{26d4} *Futures bot not started*\n`{e}`"))
                        .await;
                    last_error = e.clone();
                }
                if e == HEDGE_MODE_REFUSAL {
                    return;
                }
                // During an IP ban every request can extend it: wait until it
                // lifts rather than retrying each poll.
                let wait = rate_limit_wait_ms(&e, now_ms(), poll.as_millis() as u64)
                    .map_or(poll, Duration::from_millis);
                sleep(wait).await;
            }
        }
    };
    last_error.clear();

    // The day's baseline and halt come back from disk: a deploy restarts the
    // bot, and must not re-enable entries on a day already halted.
    let mut risk = RiskManager::with_risk_per_trade(equity, config.risk_per_trade)
        .with_limits(config.max_open_positions, config.daily_drawdown_limit)
        .with_state_file(crate::risk::state_file_from_env());
    if risk.halted {
        let msg = format!(
            "\u{1f6d1} *Still halted* after the restart: today's drawdown limit was hit earlier \
             (day open `{:.2}`). No new entries until the next UTC day.",
            risk.day_open_equity
        );
        warn!("{msg}");
        notifier.send(&msg).await;
    }
    let wallet_cfg = wallet::WalletConfig::from_env();
    let mut half_out_line = None;
    let mut wallet = wallet_cfg.is_on().then(|| {
        info!("Wallet moves on: {wallet_cfg:?}");
        let mut state = wallet::WalletState::with_file(wallet::state_file_from_env());
        if let Some(line) = state.half_out_line(&wallet_cfg) {
            info!("{line}");
            half_out_line = Some(line);
        }
        Wallet {
            client: BinanceWalletClient::new(
                &BinanceWalletClient::base_url_from_env(),
                &config.api_key,
                &config.api_secret,
            ),
            cfg: wallet_cfg,
            state,
        }
    });
    // In watch mode the wallet rule does nothing, so it stays out of Telegram.
    if let Some(line) = half_out_line.filter(|_| !watch_only()) {
        notifier.send(&format!("\u{1f4b0} {line}")).await;
    }
    let mut rate_limited_cycles = 0u32;
    loop {
        let mut wait = poll;
        match run_cycle(
            &client,
            config,
            settings.leverage,
            &mut risk,
            &notifier,
            &params,
            wallet.as_mut(),
            &mut owned,
        )
        .await
        {
            Ok(()) => {
                last_error.clear();
                rate_limited_cycles = 0;
            }
            Err(e) => {
                if let Some(ms) = rate_limit_wait_ms(&e, now_ms(), poll.as_millis() as u64) {
                    // The exchange still holds every stop (a position left
                    // without one is reported by the cycle as NO_STOP, never
                    // as this error); skipping a cycle costs nothing, and
                    // hammering turns a limit into a ban.
                    rate_limited_cycles += 1;
                    wait = Duration::from_millis(ms);
                    warn!(
                        "Binance rate limit ({rate_limited_cycles} cycles in a row); \
                         pausing {}s: {e}",
                        ms / 1000
                    );
                    if rate_limited_cycles == RATE_LIMIT_ALERT_AFTER {
                        notifier
                            .send(&format!(
                                "\u{26d4} *Binance rate limit* for {rate_limited_cycles} cycles in a \
                                 row. Stops on the exchange stay in place.\n`{e}`"
                            ))
                            .await;
                    }
                } else {
                    rate_limited_cycles = 0;
                    error!("Futures cycle error: {e}");
                    // Once per distinct error, not once per poll.
                    if e != last_error {
                        notifier.notify_error("Futures cycle", &e).await;
                        last_error = e;
                    }
                }
            }
        }
        sleep(wait).await;
    }
}

/// How long to pause after `error`, if it is Binance rate-limiting this IP
/// (`-1003`, or HTTP 418/429 bans): until a reported ban ends, otherwise one
/// poll. `None` for any other error.
fn rate_limit_wait_ms(error: &str, now: u64, poll_ms: u64) -> Option<u64> {
    if !is_rate_limited(error) {
        return None;
    }
    Some(match crate::banned_until_ms(error) {
        Some(until) if until > now => crate::ban_wait_ms(until, now, poll_ms),
        _ => poll_ms,
    })
}

/// Binance is rate-limiting or has banned this IP.
pub(crate) fn is_rate_limited(error: &str) -> bool {
    error.contains("error -1003")
        || error.contains("\"code\":-1003")
        || error.contains("banned until")
}

/// Run `call` until it succeeds, waiting `delays` between attempts; the last
/// error if every attempt fails.
async fn with_retries<T, F, Fut>(delays: &[Duration], what: &str, mut call: F) -> Result<T, String>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    let mut result = call().await;
    for delay in delays {
        let Err(e) = &result else { break };
        warn!("{what} failed ({e}); retrying in {}s", delay.as_secs());
        sleep(*delay).await;
        result = call().await;
    }
    result
}

/// Refuse to trade an account the loop cannot reason about and
/// say which pairs this balance can actually trade. Returns starting equity
/// and the startup report.
async fn startup<E: FuturesExchange>(
    ex: &E,
    config: &Config,
    settings: &FuturesSettings,
) -> Result<(f64, String), String> {
    if ex.hedge_mode().await? {
        return Err(HEDGE_MODE_REFUSAL.into());
    }
    let account = ex.account().await?;
    let max_notional = MAX_NOTIONAL_FRACTION * f64::from(settings.leverage) * account.available;
    if watch_only() {
        let pairs = config
            .trading_pairs
            .iter()
            .map(|p| p.trim_end_matches("USDC"))
            .collect::<Vec<_>>()
            .join(", ");
        return Ok((
            account.equity,
            format!("\u{1f440} *Varsel-modus* \u{b7} {pairs} \u{b7} ingen ordre"),
        ));
    }
    let mut lines = vec![format!(
        "\u{1f680} *Tempest futures started*\nEquity `{:.2}` (`{:.2}` available) \u{b7} {}x \u{b7} \
         most per position `{max_notional:.2}`",
        account.equity, account.available, settings.leverage
    )];
    for symbol in &config.trading_pairs {
        let filters = ex.filters(symbol).await?;
        // Leverage is not touched here: the bot sets its own right before its
        // own entry (`manage_symbol`), so a pair where the owner only has
        // resting orders keeps the leverage he chose.
        let price = ex
            .klines(symbol, &config.signal_interval, 1)
            .await?
            .last()
            .map_or(0.0, |c| c.close);
        let smallest = filters.min_tradable_quantity(price) * price;
        lines.push(if smallest > max_notional {
            format!(
                "\u{26a0}\u{fe0f} *{symbol}*: smallest order `{smallest:.2}` is more than this \
                 account can hold at {}x; it will not trade",
                settings.leverage
            )
        } else {
            format!("*{symbol}*: smallest order `{smallest:.2}`")
        });
    }
    Ok((account.equity, lines.join("\n")))
}

#[allow(clippy::too_many_arguments)]
async fn run_cycle<E: FuturesExchange, W: WalletExchange>(
    ex: &E,
    config: &Config,
    leverage: u32,
    risk: &mut RiskManager,
    notifier: &Notifier,
    params: &StrategyParams,
    wallet: Option<&mut Wallet<W>>,
    owned: &mut Owned,
) -> Result<(), String> {
    if watch_only() {
        watch_services(ex, config, notifier, &BTreeSet::new()).await?;
        let signals = std::env::var("WATCH_SIGNALS")
            .map(|v| v.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        for symbol in config.trading_pairs.iter().filter(|_| signals) {
            match watch_symbol(ex, config, leverage, symbol, notifier, params).await {
                Ok(()) => {}
                Err(e) if is_rate_limited(&e) => return Err(e),
                Err(e) => warn!("{symbol}: watch failed: {e}"),
            }
        }
        return Ok(());
    }
    let positions = ex.positions().await?;
    if std::env::var("FORCE_CLOSE").unwrap_or_default() == "true" {
        warn!("FORCE_CLOSE is set: closing every futures position");
        for pos in positions
            .iter()
            .filter(|p| config.trading_pairs.contains(&p.symbol))
        {
            close_position(ex, pos, "FORCE_CLOSE", true, notifier).await?;
        }
        return Ok(());
    }

    let account = ex.account().await?;
    risk.check_day_reset(account.equity);
    if let Err(e) = record_transfers(ex, risk).await {
        warn!("Futures transfers not read this cycle: {e}");
    }
    if !risk.halted && risk.check_drawdown(account.equity) {
        notifier
            .notify_halt(risk.drawdown_pct(account.equity), account.equity)
            .await;
    }

    // Profit out or a top-up in. After a move the account read above is out
    // of date, so the cycle ends here and entries wait for the next one.
    if let Some(w) = wallet {
        let moved = wallet::run(
            &w.client,
            ex,
            &w.cfg,
            &mut w.state,
            account,
            &positions,
            risk,
            notifier,
            now_ms(),
        )
        .await;
        if moved != Moved::Nothing {
            return Ok(());
        }
    }

    let mut open = positions
        .iter()
        .filter(|p| config.trading_pairs.contains(&p.symbol))
        .count();
    let mut traded = false;
    for symbol in &config.trading_pairs {
        let pos = positions.iter().find(|p| &p.symbol == symbol);
        // A position the bot did not open is the owner's: it gets the watch
        // services at the end of the cycle and nothing from here.
        if let Some(p) = pos.filter(|p| !owned.is_owned(p)) {
            if let Some((recorded, qty)) = owned.entry_of(symbol) {
                if recorded == p.is_short() {
                    // Bigger than the bot opened: the owner added to it or
                    // re-opened it. The stop on this side now protects his
                    // position, so nothing is cancelled.
                    let side = if p.is_short() { "SHORT" } else { "LONG" };
                    info!(
                        "{symbol}: the {side} position ({}) is bigger than the bot opened ({qty}); \
                         the owner's now",
                        p.amount.abs()
                    );
                    clear_record(owned, symbol, notifier).await;
                    notifier
                        .send(&format!(
                            "\u{2139}\u{fe0f} *{}* {side} er st\u{f8}rre enn det botten \u{e5}pnet \
                             (`{}` mot `{qty}`).\nDen regnes som din n\u{e5}: botten styrer den ikke \
                             lenger. Stoppen st\u{e5}r.",
                            symbol.trim_end_matches("USDC"),
                            p.amount.abs()
                        ))
                        .await;
                    continue;
                }
                info!(
                    "{symbol}: stale ownership record (the position is {}); dropped",
                    if p.is_short() { "SHORT" } else { "LONG" }
                );
                // What rests on the recorded side can only be the bot's gone
                // position's; the owner's orders close the other side.
                if let Err(e) = cancel_own_leftovers(ex, symbol, recorded).await {
                    warn!("{symbol}: leftovers of the stale record not cancelled: {e}");
                    continue;
                }
                clear_record(owned, symbol, notifier).await;
            }
            continue;
        }
        let adds_allowed = !risk.halted && !entries_paused();
        let entries_allowed = adds_allowed && open < config.max_open_positions;
        match manage_symbol(
            ex,
            config,
            leverage,
            symbol,
            pos,
            entries_allowed,
            adds_allowed,
            notifier,
            params,
            owned,
        )
        .await
        {
            Ok(Traded::Opened) => {
                traded = true;
                open += 1;
            }
            Ok(Traded::Closed) => traded = true,
            Ok(Traded::Nothing) => {}
            // Before the rate-limit arm: this error may carry a -1003 from
            // the refused stop, and must reach the owner, not the back-off.
            Err(e) if e.starts_with(NO_STOP) => {
                error!("{symbol}: {e}");
                notifier
                    .send(&format!(
                        "\u{1f6a8} *{symbol}* has NO STOP on the exchange. Place one by hand \
                         or close the position; the bot tries again next cycle.\n`{e}`"
                    ))
                    .await;
            }
            // A rate limit hits every pair alike: stop the cycle and let
            // the loop's back-off handle it, rather than spend more
            // requests and send one alert per pair.
            Err(e) if is_rate_limited(&e) => return Err(e),
            Err(e) => {
                error!("{symbol}: {e}");
                notifier.notify_error(symbol, &e).await;
            }
        }
    }

    if traded {
        let after = ex.account().await?;
        notifier
            .send(&format!(
                "\u{1f4ca} *Futures summary*\nEquity `{:.2}` (`{:.2}` available)\nToday `{:+.2}`",
                after.equity,
                after.available,
                risk.day_pnl(after.equity)
            ))
            .await;
    }
    // The owner's positions get what watch mode gives them; the bot's own are
    // skipped by the stop guard and the pyramid and quiet about SL/TP moves.
    watch_services(ex, config, notifier, &owned.symbols()).await
}

/// What the owner's positions get, in watch mode and beside trading: the
/// pyramid, the stop guard, the position book and the Telegram status.
/// Positions on `own` are the bot's: the pyramid and the guard leave them
/// alone and their SL/TP changes are not announced.
async fn watch_services<E: FuturesExchange>(
    ex: &E,
    config: &Config,
    notifier: &Notifier,
    own: &BTreeSet<String>,
) -> Result<(), String> {
    if let Err(e) = pyramid(ex, notifier, own).await {
        if e.contains(NO_STOP) || is_rate_limited(&e) {
            return Err(e);
        }
        warn!("pyramid: {e}");
    }
    if let Err(e) = guard_stops(ex, notifier, own).await {
        if e.contains(NO_STOP) || is_rate_limited(&e) {
            return Err(e);
        }
        warn!("stop guard: {e}");
    }
    match write_book(ex, config).await {
        Ok((positions, orders)) => {
            for msg in status_updates(now_ms(), &positions, &orders, own) {
                notifier.send(&msg).await;
            }
        }
        Err(e) if is_rate_limited(&e) => return Err(e),
        Err(e) => warn!("position report not written: {e}"),
    }
    Ok(())
}

const OWNED_FILE: &str = "owned-positions.txt";

/// The positions the bot opened itself, as symbol -> (is_short, quantity of
/// the entry order), remembered in `owned-positions.txt` (`SYMBOL LONG|SHORT
/// QTY` per line) so a restart keeps them. Every other position on the
/// trading pairs is the owner's, and so is one bigger than the bot opened.
#[derive(Debug, Default)]
struct Owned {
    file: Option<PathBuf>,
    set: BTreeMap<String, (bool, f64)>,
    /// Why the record could not be read, until `take_read_error` hands it on.
    read_error: Option<String>,
}

/// One Telegram alert per process run for each of the two record problems
/// (not read, not saved): a signal stays valid for hours and the cycle runs
/// every five minutes.
static OWNED_UNREAD_ALERTED: AtomicBool = AtomicBool::new(false);
static OWNED_UNSAVED_ALERTED: AtomicBool = AtomicBool::new(false);

async fn ownership_alert(notifier: &Notifier, once: &AtomicBool, text: &str) {
    error!("{text}");
    if !once.swap(true, Ordering::SeqCst) {
        notifier.send(text).await;
    }
}

/// Forget the record of `symbol`. A failed write is an alert, not a stop:
/// memory is cleared anyway.
async fn clear_record(owned: &mut Owned, symbol: &str, notifier: &Notifier) {
    own_pyramid_forget(symbol);
    if let Err(e) = owned.clear(symbol) {
        warn!("{symbol}: ownership record not updated: {e}");
        ownership_alert(
            notifier,
            &OWNED_UNSAVED_ALERTED,
            &format!(
                "\u{1f6a8} Ownership record not saved ({e}). No new entries until it can be written."
            ),
        )
        .await;
    }
}

impl Owned {
    /// The record in `path`; a missing or unreadable file is an empty one.
    fn load(path: PathBuf) -> Self {
        let mut set = BTreeMap::new();
        let mut read_error = None;
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                for line in text.lines() {
                    let mut parts = line.split_whitespace();
                    let parsed = match (parts.next(), parts.next(), parts.next(), parts.next()) {
                        (None, _, _, _) => continue,
                        (Some(sym), Some(side @ ("LONG" | "SHORT")), Some(qty), None) => qty
                            .parse::<f64>()
                            .ok()
                            .filter(|q| q.is_finite() && *q > 0.0)
                            .map(|q| (sym.to_string(), (side == "SHORT", q))),
                        _ => None,
                    };
                    match parsed {
                        Some((sym, entry)) => {
                            set.insert(sym, entry);
                        }
                        None => warn!("{}: ignoring line {line:?}", path.display()),
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                warn!("{}: not read: {e}", path.display());
                read_error = Some(format!("{}: {e}", path.display()));
            }
        }
        Self {
            file: Some(path),
            set,
            read_error,
        }
    }

    fn take_read_error(&mut self) -> Option<String> {
        self.read_error.take()
    }

    /// The bot opened this position: same pair, same side, and no bigger
    /// than its entry order (a bigger one has the owner's money in it).
    fn is_owned(&self, pos: &FuturesPosition) -> bool {
        self.set.get(&pos.symbol).is_some_and(|(short, qty)| {
            *short == pos.is_short() && pos.amount.abs() <= qty * (1.0 + 1e-9)
        })
    }

    /// A record on this pair, either side.
    #[cfg(test)]
    fn has(&self, symbol: &str) -> bool {
        self.set.contains_key(symbol)
    }

    /// The recorded side and entry quantity of this pair.
    fn entry_of(&self, symbol: &str) -> Option<(bool, f64)> {
        self.set.get(symbol).copied()
    }

    /// The recorded side of this pair: `Some(is_short)`.
    fn side_of(&self, symbol: &str) -> Option<bool> {
        self.entry_of(symbol).map(|(short, _)| short)
    }

    /// Record the entry. If it cannot be written the record is as it was: a
    /// position the bot opened would otherwise look like the owner's after
    /// a restart.
    fn mark(&mut self, symbol: &str, short: bool, qty: f64) -> Result<(), String> {
        let before = self.set.clone();
        // The pair was flat or the bot's own: one side at a time.
        self.set.insert(symbol.to_string(), (short, qty));
        let saved = self.save();
        if saved.is_err() {
            self.set = before;
        }
        saved
    }

    /// Memory is cleared even when the write fails.
    fn clear(&mut self, symbol: &str) -> Result<(), String> {
        if self.set.remove(symbol).is_some() {
            return self.save();
        }
        Ok(())
    }

    fn symbols(&self) -> BTreeSet<String> {
        self.set.keys().cloned().collect()
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.file else {
            return Ok(());
        };
        let text: String = self
            .set
            .iter()
            .map(|(s, (short, qty))| {
                format!("{s} {} {qty}\n", if *short { "SHORT" } else { "LONG" })
            })
            .collect();
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, text)
            .and_then(|_| std::fs::rename(&tmp, path))
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Cancel what certainly belongs to a position of the bot on the `short`
/// side: close-position orders on its closing side. Plain orders, orders
/// with a quantity and anything on the other side may be the owner's.
async fn cancel_own_leftovers<E: FuturesExchange>(
    ex: &E,
    symbol: &str,
    short: bool,
) -> Result<(), String> {
    let closing = if short { Side::Buy } else { Side::Sell };
    for order in ex.trigger_orders(symbol).await? {
        if order.side == closing && order.quantity == 0.0 {
            info!("{symbol}: cancelling the bot's leftover order {}", order.id);
            ex.cancel_trigger(symbol, order.id).await?;
        }
    }
    Ok(())
}

const OWN_PYRAMID_FILE: &str = "own-pyramid.txt";

/// `SYMBOL close_time_ms` per pair: the newest signal candle used up for
/// entries. The lab evaluates a pair once per closed candle, at its close; the
/// live loop sees the same closed candle every cycle for hours, so without
/// this it would re-enter right after a stop-out, enter hours late when the
/// 1h gate or a slot opens, or enter on a stale candle after a restart.
const ENTRY_CANDLES_FILE: &str = "entry-candles.txt";
/// An entry is made only this long after its candle closed: several 5-minute
/// polls of slack for API hiccups, yet shorter than an hour, so the 1h RSI
/// gate cannot change state inside the window.
const ENTRY_FRESH_MS: u64 = 30 * 60 * 1000;
/// The newest 1-minute candle may have opened at most this long ago to count
/// as the live price.
const LIVE_CANDLE_MAX_AGE_MS: u64 = 180_000;
static ENTRY_CANDLE_UNSAVED_ALERTED: AtomicBool = AtomicBool::new(false);

fn entry_candles_file() -> std::path::PathBuf {
    crate::risk::state_dir_from_env().join(ENTRY_CANDLES_FILE)
}

/// The used-up candles per pair. Lines that do not parse are ignored; a file
/// that cannot be read counts as empty (and is warned about unless absent).
fn entry_candles_load(file: &std::path::Path) -> std::collections::BTreeMap<String, u64> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                warn!("{}: not read: {e}", file.display());
            }
            return Default::default();
        }
    };
    let mut map = std::collections::BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            [sym, ms] if ms.parse::<u64>().is_ok() => {
                map.insert(sym.to_string(), ms.parse::<u64>().unwrap_or(0));
            }
            _ => warn!("{}: ignoring line {line:?}", file.display()),
        }
    }
    map
}

/// Use up the candle closing at `close_time` for `symbol`. Written only when
/// the stored value changes; it never goes back.
fn entry_candle_use(symbol: &str, close_time: u64) -> Result<(), String> {
    let file = entry_candles_file();
    let mut map = entry_candles_load(&file);
    if map.get(symbol).is_some_and(|t| *t >= close_time) {
        return Ok(());
    }
    map.insert(symbol.to_string(), close_time);
    let mut text = String::new();
    for (s, t) in &map {
        text.push_str(&s.to_string());
        text.push(' ');
        text.push_str(&t.to_string());
        text.push('\n');
    }
    write_atomic(&file, &text)
}

/// `PYRAMID_PARTS` and friends: scale into the bot's own winners, in equal
/// parts. Off unless `PYRAMID_PARTS` is 2 or more (5 at most).
#[derive(Debug, Clone, Copy, PartialEq)]
struct OwnPyramid {
    /// Parts in all, the entry included.
    parts: u32,
    /// Further daily ATRs (at entry) between adds.
    step_atr: f64,
    /// Share of the gain made before an add that the stop keeps.
    keep: f64,
    /// An add may not take the notional above this many times the equity.
    max_x: f64,
}

impl OwnPyramid {
    fn from_env() -> Option<Self> {
        let num = |k: &str| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite())
        };
        let parts = std::env::var("PYRAMID_PARTS")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(1);
        if parts < 2 {
            return None;
        }
        Some(Self {
            parts: parts.min(5),
            step_atr: num("PYRAMID_STEP_ATR").filter(|v| *v > 0.0).unwrap_or(0.5),
            keep: Self::keep_from_env(),
            max_x: num("PYRAMID_MAX_X").filter(|v| *v > 0.0).unwrap_or(10.0),
        })
    }

    /// `PYRAMID_KEEP_PCT` as a share, read whether or not adds are on: a stop
    /// still pending after an add is placed with it either way.
    fn keep_from_env() -> f64 {
        std::env::var("PYRAMID_KEEP_PCT")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(50.0)
            .clamp(0.0, 95.0)
            / 100.0
    }
}

/// How far the entry price of the position may differ from the one on its
/// scaling line, as a share of it. The line holds the entry exactly as the
/// exchange gave it (an f64 printed with `{}` reads back to the same value),
/// or after an add the average of the fill; an unchanged position differs by
/// rounding only (1e-8 or so), so 0.05 % leaves a wide margin and still
/// separates another trade at nearly the same price.
const OWN_ENTRY_TOLERANCE: f64 = 0.0005;

/// One owned position being scaled: the first fill and what the adds are
/// measured from, and the position it describes (`held` at average `entry`),
/// so an add never lands on another trade. `pending` is a stop level still to
/// be placed after an add (0 when none). Line: `SYMBOL LONG|SHORT first_price
/// atr first_qty adds held entry pending`.
#[derive(Debug, Clone, PartialEq)]
struct OwnLeg {
    symbol: String,
    short: bool,
    first_price: f64,
    atr: f64,
    first_qty: f64,
    adds: u32,
    held: f64,
    entry: f64,
    pending: f64,
}

fn own_pyramid_load(file: &std::path::Path) -> Vec<OwnLeg> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                warn!("{}: not read: {e}", file.display());
            }
            return Vec::new();
        }
    };
    let mut legs: Vec<OwnLeg> = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split_whitespace().collect();
        let leg = match f.as_slice() {
            [sym, side @ ("LONG" | "SHORT"), price, atr, qty, adds, held, entry, pending] => {
                let pos = |v: &str| v.parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0);
                let none = |v: &str| v.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0);
                match (
                    pos(price),
                    pos(atr),
                    pos(qty),
                    adds.parse::<u32>().ok(),
                    pos(held),
                    pos(entry),
                    none(pending),
                ) {
                    (
                        Some(first_price),
                        Some(atr),
                        Some(first_qty),
                        Some(adds),
                        Some(held),
                        Some(entry),
                        Some(pending),
                    ) => Some(OwnLeg {
                        symbol: sym.to_string(),
                        short: *side == "SHORT",
                        first_price,
                        atr,
                        first_qty,
                        adds,
                        held,
                        entry,
                        pending,
                    }),
                    _ => None,
                }
            }
            _ => None,
        };
        match leg {
            Some(l) => {
                legs.retain(|o| o.symbol != l.symbol);
                legs.push(l);
            }
            None => warn!("{}: ignoring line {line:?}", file.display()),
        }
    }
    legs
}

/// Write `text` to `path` through a temporary file, so a crash leaves the old
/// or the new file and never half of one.
fn write_atomic(path: &std::path::Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn own_pyramid_save(file: &std::path::Path, legs: &[OwnLeg]) -> Result<(), String> {
    let text: String = legs
        .iter()
        .map(|l| {
            format!(
                "{} {} {} {} {} {} {} {} {}\n",
                l.symbol,
                if l.short { "SHORT" } else { "LONG" },
                l.first_price,
                l.atr,
                l.first_qty,
                l.adds,
                l.held,
                l.entry,
                l.pending
            )
        })
        .collect();
    write_atomic(file, &text)
}

/// Drop the line of `symbol`, when there is one. Nothing is written when the
/// feature never made a file.
fn own_pyramid_forget(symbol: &str) {
    let file = crate::risk::state_dir_from_env().join(OWN_PYRAMID_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return;
    };
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| l.split_whitespace().next() != Some(symbol))
        .collect();
    if kept.len() != text.lines().count() {
        let body: String = kept.iter().map(|l| format!("{l}\n")).collect();
        if let Err(e) = write_atomic(&file, &body) {
            warn!("{symbol}: scaling state not cleared: {e}");
        }
    }
}

/// After an entry: remember its fill price, quantity and the ATR its stop
/// used, so the adds can be measured from them. No state (and so no adds)
/// when the position cannot be read back.
async fn own_pyramid_start<E: FuturesExchange>(ex: &E, symbol: &str, short: bool, atr: f64) {
    let positions = match ex.positions().await {
        Ok(p) => p,
        Err(e) => {
            warn!("{symbol}: scaling not started, position not read: {e}");
            return;
        }
    };
    let Some(p) = positions
        .iter()
        .find(|p| p.symbol == symbol && p.amount != 0.0 && p.is_short() == short)
    else {
        warn!("{symbol}: scaling not started, no position to measure from");
        return;
    };
    let (price, qty) = (p.entry_price, p.amount.abs());
    if !(price > 0.0 && qty > 0.0 && atr.is_finite() && atr > 0.0) {
        warn!("{symbol}: scaling not started: price {price}, quantity {qty}, ATR {atr}");
        return;
    }
    let file = crate::risk::state_dir_from_env().join(OWN_PYRAMID_FILE);
    let mut legs = own_pyramid_load(&file);
    legs.retain(|l| l.symbol != symbol);
    legs.push(OwnLeg {
        symbol: symbol.to_string(),
        short,
        first_price: price,
        atr,
        first_qty: qty,
        adds: 0,
        held: qty,
        entry: price,
        pending: 0.0,
    });
    if let Err(e) = own_pyramid_save(&file, &legs) {
        warn!("{symbol}: scaling state not saved, no adds on this position: {e}");
    }
}

/// The new average entry after `add_qty` filled at `fill`, and the stop that
/// keeps `keep` of the gain made before the add (the owner's pyramid rule):
/// the average less (short) or plus (long) `keep x before / total`, as long
/// as that is on the far side of the mark, else the average itself.
fn own_add_stop(
    short: bool,
    qty: f64,
    entry: f64,
    mark: f64,
    add_qty: f64,
    fill: f64,
    keep: f64,
) -> (f64, f64) {
    let total = qty + add_qty;
    let avg = (qty * entry + add_qty * fill) / total;
    (
        avg,
        own_stop_level(short, qty, entry, mark, total, avg, keep),
    )
}

/// The stop of `own_add_stop` for a known new average `avg` of `total`.
fn own_stop_level(
    short: bool,
    qty: f64,
    entry: f64,
    mark: f64,
    total: f64,
    avg: f64,
    keep: f64,
) -> f64 {
    let before = qty * (entry - mark).abs();
    let locked = keep * before / total;
    let wanted = if short { avg - locked } else { avg + locked };
    if (short && wanted > mark) || (!short && wanted < mark) {
        wanted
    } else {
        avg
    }
}

/// Place the stop `level` the line has pending; clear it when it is placed.
/// Only a rate limit or a position left without a stop is an error.
async fn own_pending_stop<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    pos: &FuturesPosition,
    file: &std::path::Path,
    legs: &mut [OwnLeg],
    i: usize,
    notifier: &Notifier,
) -> Result<bool, String> {
    let level = legs[i].pending;
    let moved = move_stop(
        ex,
        filters,
        pos,
        level,
        0.0,
        StopMove::Keep,
        notifier,
        &RETRY_DELAYS,
    )
    .await;
    match moved {
        Ok(()) => {
            legs[i].pending = 0.0;
            if let Err(e) = own_pyramid_save(file, legs) {
                warn!("{}: pending stop not cleared: {e}", pos.symbol);
            }
            Ok(true)
        }
        Err(e) if e.contains(NO_STOP) || is_rate_limited(&e) => Err(e),
        Err(e) => {
            warn!(
                "{}: stop after the add not moved, will retry: {e}",
                pos.symbol
            );
            Ok(false)
        }
    }
}

/// What `own_line_current` found.
enum OwnLine {
    /// No line, or it was dropped: the position is not the one it describes.
    Absent,
    /// The line was brought up to date with a fill it did not know of and its
    /// stop placed; nothing more is done to the position in this cycle.
    Synced,
    /// The line describes this very position: file, all lines, index.
    Current(std::path::PathBuf, Vec<OwnLeg>, usize),
}

/// The scaling line of `pos`, when it describes this very position. Only a
/// rate limit or a position left without a stop is an error. Never places an
/// add.
async fn own_line_current<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    pos: &FuturesPosition,
    keep: f64,
    notifier: &Notifier,
    owned: &mut Owned,
) -> Result<OwnLine, String> {
    let symbol = pos.symbol.as_str();
    let short = pos.is_short();
    let file = crate::risk::state_dir_from_env().join(OWN_PYRAMID_FILE);
    let mut legs = own_pyramid_load(&file);
    let Some(i) = legs
        .iter()
        .position(|l| l.symbol == symbol && l.short == short)
    else {
        return Ok(OwnLine::Absent);
    };
    let mark = pos.mark_price;
    let held = pos.amount.abs();
    let tol = filters.step_size / 2.0;
    // The line must describe this very position.
    if held > legs[i].held + tol {
        // A fill the line does not know of (a crash after the order, or an
        // errored order whose position read failed): take it as the fill.
        if !owned.is_owned(pos) {
            own_pyramid_forget(symbol);
            return Ok(OwnLine::Absent);
        }
        let l = legs[i].clone();
        legs[i].pending = own_stop_level(short, l.held, l.entry, mark, held, pos.entry_price, keep);
        legs[i].held = held;
        legs[i].entry = pos.entry_price;
        if let Err(e) = own_pyramid_save(&file, &legs) {
            warn!("{symbol}: scaling state not saved: {e}");
        }
        if let Err(e) = owned.mark(symbol, short, held) {
            warn!("{symbol}: ownership record not updated: {e}");
        }
        info!("{symbol}: a fill the state did not know of is taken as the add");
        own_pending_stop(ex, filters, pos, &file, &mut legs, i, notifier).await?;
        return Ok(OwnLine::Synced);
    }
    if held < legs[i].held - tol
        || (pos.entry_price - legs[i].entry).abs() > OWN_ENTRY_TOLERANCE * legs[i].entry
    {
        info!("{symbol}: the position is not the one the scaling state describes; dropped");
        own_pyramid_forget(symbol);
        return Ok(OwnLine::Absent);
    }
    Ok(OwnLine::Current(file, legs, i))
}

/// A stop still pending after an add is retried every cycle, whatever else
/// is switched off: paused, halted, locked, no candles, or `PYRAMID_PARTS`
/// unset. Makes no add. Returns whether the line was only brought up to date
/// with a fill it did not know of, which ends this cycle's scaling. Only a
/// rate limit or a position left without a stop is an error; any other
/// failure is a warning and the next cycle retries.
async fn own_pending_retry<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    pos: &FuturesPosition,
    notifier: &Notifier,
    owned: &mut Owned,
) -> Result<bool, String> {
    let result: Result<bool, String> = async {
        let keep = OwnPyramid::keep_from_env();
        match own_line_current(ex, filters, pos, keep, notifier, owned).await? {
            OwnLine::Absent => Ok(false),
            OwnLine::Synced => Ok(true),
            OwnLine::Current(file, mut legs, i) => {
                if legs[i].pending > 0.0 && owned.is_owned(pos) {
                    own_pending_stop(ex, filters, pos, &file, &mut legs, i, notifier).await?;
                }
                Ok(false)
            }
        }
    }
    .await;
    match result {
        Err(e) if e.contains(NO_STOP) || is_rate_limited(&e) => Err(e),
        Err(e) => {
            warn!("{}: pending stop not retried: {e}", pos.symbol);
            Ok(false)
        }
        Ok(synced) => Ok(synced),
    }
}

/// One add to an owned winner when the mark has moved a further step. Only a
/// rate limit or a position left without a stop is an error.
async fn own_pyramid_add<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    pos: &FuturesPosition,
    rule: &OwnPyramid,
    notifier: &Notifier,
    owned: &mut Owned,
) -> Result<(), String> {
    let symbol = pos.symbol.as_str();
    let short = pos.is_short();
    let mark = pos.mark_price;
    let held = pos.amount.abs();
    let tol = filters.step_size / 2.0;
    let OwnLine::Current(file, mut legs, i) =
        own_line_current(ex, filters, pos, rule.keep, notifier, owned).await?
    else {
        return Ok(());
    };
    // A stop still to be tightened comes before anything new.
    if legs[i].pending > 0.0
        && !own_pending_stop(ex, filters, pos, &file, &mut legs, i, notifier).await?
    {
        return Ok(());
    }
    let leg = legs[i].clone();
    if leg.adds + 1 >= rule.parts {
        return Ok(());
    }
    let distance = f64::from(leg.adds + 1) * rule.step_atr * leg.atr;
    let due = mark > 0.0
        && if short {
            mark <= leg.first_price - distance
        } else {
            mark >= leg.first_price + distance
        };
    if !due {
        return Ok(());
    }
    let Some((recorded_short, recorded)) = owned.entry_of(symbol) else {
        return Ok(());
    };
    if recorded_short != short {
        return Ok(());
    }
    let step = leg.adds + 1;
    let label = if short { "SHORT" } else { "LONG" };
    // Whatever happens next, this step is used: no retry every cycle.
    let use_step = |legs: &mut Vec<OwnLeg>| -> Result<(), String> {
        legs[i].adds = step;
        own_pyramid_save(&file, legs)
    };

    let equity = ex.account().await?.equity;
    // Equal notional parts, capped at PYRAMID_MAX_X times the equity.
    let room = (rule.max_x * equity - held * mark) / mark;
    let wanted_qty = (leg.first_qty * leg.first_price / mark).min(room);
    let qty = filters.round_quantity(wanted_qty.max(0.0));
    if let Err(e) = filters.check_order(qty, mark) {
        info!("{symbol}: add {step}/{} skipped: {e}", rule.parts - 1);
        if let Err(e) = use_step(&mut legs) {
            warn!("{symbol}: scaling state not saved: {e}");
        }
        return Ok(());
    }

    // The stop the position will have, against where it would be liquidated.
    let (est_avg, est_level) =
        own_add_stop(short, held, pos.entry_price, mark, qty, mark, rule.keep);
    let closing = if short { Side::Buy } else { Side::Sell };
    let current = ex
        .trigger_orders(symbol)
        .await?
        .into_iter()
        .filter(|o| o.kind == Some(TriggerKind::Stop) && o.side == closing)
        .map(|o| o.trigger_price)
        .reduce(|a, b| if short { a.min(b) } else { a.max(b) });
    let stop_after = match current {
        Some(c) if short => c.min(est_level),
        Some(c) => c.max(est_level),
        None => est_level,
    };
    if let Some(liq) = liquidation_price(est_avg, held + qty, equity, short) {
        if (short && stop_after >= liq) || (!short && stop_after <= liq) {
            info!(
                "{symbol}: add {step}/{} skipped: stop {stop_after:.2} would lie beyond the \
                 liquidation price {liq:.2}",
                rule.parts - 1
            );
            if let Err(e) = use_step(&mut legs) {
                warn!("{symbol}: scaling state not saved: {e}");
            }
            return Ok(());
        }
    }

    // Record first, so the bigger position is still the bot's own when the
    // order has gone out. Then the step, so a crash does not repeat it.
    if let Err(e) = owned.mark(symbol, short, held + qty) {
        ownership_alert(
            notifier,
            &OWNED_UNSAVED_ALERTED,
            &format!("\u{1f6a8} Ownership record not saved ({e}). No add to {symbol}."),
        )
        .await;
        return Ok(());
    }
    if let Err(e) = use_step(&mut legs) {
        warn!("{symbol}: scaling state not saved, no add: {e}");
        if let Err(r) = owned.mark(symbol, short, recorded) {
            warn!("{symbol}: ownership record not put back: {r}");
        }
        return Ok(());
    }

    let side = if short { Side::Sell } else { Side::Buy };
    // `confirmed`: the order errored but the position shows it filled.
    let (price, filled, avg, total, confirmed) = match ex
        .market_order(symbol, side, qty, false)
        .await
    {
        Ok(fill) => {
            let price = if fill.average_price > 0.0 {
                fill.average_price
            } else {
                mark
            };
            let filled = if fill.filled_quantity > 0.0 {
                fill.filled_quantity
            } else {
                qty
            };
            let avg = (held * pos.entry_price + filled * price) / (held + filled);
            (price, filled, avg, held + filled, false)
        }
        Err(e) => {
            let parts = rule.parts - 1;
            warn!("{symbol}: add {step}/{parts} failed: {e}");
            // The error may hide a fill: the position says. A record
            // bigger than the position is harmless, a smaller one hands
            // it over.
            match ex.positions().await {
                Ok(now) => {
                    let grew = now
                        .iter()
                        .find(|p| p.symbol == symbol && p.amount != 0.0 && p.is_short() == short)
                        .filter(|p| p.amount.abs() > held * (1.0 + 1e-9) + tol);
                    match grew {
                        Some(p) => (
                            mark,
                            p.amount.abs() - held,
                            p.entry_price,
                            p.amount.abs(),
                            true,
                        ),
                        None => {
                            if let Err(r) = owned.mark(symbol, short, recorded) {
                                warn!("{symbol}: ownership record not put back: {r}");
                            }
                            notifier
                                    .send(&format!(
                                        "\u{26a0}\u{fe0f} *{symbol}* {label} add {step}/{parts} failed: `{e}`. Not retried."
                                    ))
                                    .await;
                            return if is_rate_limited(&e) { Err(e) } else { Ok(()) };
                        }
                    }
                }
                Err(r) => {
                    warn!("{symbol}: add not confirmed, record kept: {r}");
                    notifier
                            .send(&format!(
                                "\u{26a0}\u{fe0f} *{symbol}* {label} add {step}/{parts} failed: `{e}`. Position not confirmed. Not retried."
                            ))
                            .await;
                    return if is_rate_limited(&e) {
                        Err(e)
                    } else if is_rate_limited(&r) {
                        Err(r)
                    } else {
                        Ok(())
                    };
                }
            }
        }
    };
    // The record is exactly the position now: a later add by the owner makes
    // it bigger than the record.
    if let Err(e) = owned.mark(symbol, short, total) {
        warn!("{symbol}: ownership record not trimmed: {e}");
    }
    let level = own_stop_level(short, held, pos.entry_price, mark, total, avg, rule.keep);
    // The line describes the new position and the stop still to be placed,
    // saved before the stop is touched.
    legs[i].held = total;
    legs[i].entry = avg;
    legs[i].pending = level;
    if let Err(e) = own_pyramid_save(&file, &legs) {
        warn!("{symbol}: scaling state not saved: {e}");
    }
    let grown = FuturesPosition {
        amount: if short { -total } else { total },
        entry_price: avg,
        mark_price: mark,
        ..pos.clone()
    };
    let shown = round_away(filters, level, !short);
    let moved = own_pending_stop(ex, filters, &grown, &file, &mut legs, i, notifier).await;
    let stop_text = match &moved {
        Ok(true) => format!("stop `{shown}`"),
        Ok(false) => format!("stop NOT moved yet (wanted `{shown}`, retried next cycle)"),
        Err(_) => format!("stop NOT moved (wanted `{shown}`), see the alert"),
    };
    let msg = if confirmed {
        format!(
            "\u{2795} *{symbol}* {label} add {step}/{}: `{filled}` (fill confirmed from the position) \u{b7} position `{total}` avg `{avg:.2}` \u{b7} {stop_text}",
            rule.parts - 1
        )
    } else {
        format!(
            "\u{2795} *{symbol}* {label} add {step}/{}: `{filled}` @ `{price:.2}` \u{b7} position `{total}` avg `{avg:.2}` \u{b7} {stop_text}",
            rule.parts - 1
        )
    };
    info!("{msg}");
    notifier.send(&msg).await;
    moved.map(|_| ())
}

#[derive(Debug, PartialEq)]
enum Traded {
    Nothing,
    Opened,
    Closed,
}

#[allow(clippy::too_many_arguments)]
async fn manage_symbol<E: FuturesExchange>(
    ex: &E,
    config: &Config,
    leverage: u32,
    symbol: &str,
    pos: Option<&FuturesPosition>,
    entries_allowed: bool,
    adds_allowed: bool,
    notifier: &Notifier,
    params: &StrategyParams,
    owned: &mut Owned,
) -> Result<Traded, String> {
    let filters = ex.filters(symbol).await?;
    let candles = closed_candles(ex, config, symbol).await;
    let snap = candles.as_ref().ok().and_then(|(trend, signal)| {
        let price = signal.last()?.close;
        strategy::compute_indicators(trend, signal, price)
    });

    if let Some(pos) = pos {
        // Protection first: it must not depend on candles being available.
        ensure_stop(
            ex,
            &filters,
            pos,
            snap.as_ref().map(|s| s.atr_14),
            params.stop_atr,
            notifier,
            &RETRY_DELAYS,
        )
        .await?;
        // Holding the bot's own position on this candle uses it up: the lab
        // gives no entry on a candle that closes with a position open.
        if let (Ok((_, signal)), true) = (candles.as_ref(), owned.is_owned(pos)) {
            if let Some(c) = signal.last() {
                if let Err(e) = entry_candle_use(symbol, c.close_time) {
                    warn!("{symbol}: entry candle not saved: {e}");
                }
            }
        }
        // A stop still pending after an add is retried whatever else is off.
        let synced = own_pending_retry(ex, &filters, pos, notifier, owned).await?;
        // Before the break-even rule: once that has moved the stop, the
        // original risk can no longer be read from it. A trailing stop takes
        // the target's place, so none is put back then.
        let trailing = params.trailing_stop_atr > 0.0;
        if !trailing {
            ensure_target(ex, &filters, pos, notifier).await?;
        }
        if params.breakeven_reached(
            pos.is_short(),
            pos.entry_price,
            pos.mark_price,
            f64::from(leverage),
        ) {
            move_stop_to_entry(ex, &filters, pos, notifier, &RETRY_DELAYS).await?;
        }
        let atr = snap
            .as_ref()
            .map(|s| s.atr_14)
            .filter(|a| a.is_finite() && *a > 0.0);
        if let (true, Some(atr)) = (trailing, atr) {
            let level = trailing_level(
                pos.is_short(),
                pos.mark_price,
                atr,
                params.trailing_stop_atr,
            );
            let moved = move_stop(
                ex,
                &filters,
                pos,
                level,
                TRAIL_MIN_STEP_ATR * atr,
                StopMove::Trail,
                notifier,
                &RETRY_DELAYS,
            )
            .await;
            // A position left without a stop, or a rate limit, ends the
            // cycle as before; any other refusal is logged and the signal
            // exit below still runs.
            if let Err(e) = moved {
                if e.contains(NO_STOP) || is_rate_limited(&e) {
                    return Err(e);
                }
                warn!("{symbol}: trailing stop not moved: {e}");
            }
        }
        if let Some(level) = keep_level(pos, f64::from(leverage), &KeepProfit::from_env()) {
            let step = atr.map_or(0.0, |a| TRAIL_MIN_STEP_ATR * a);
            let moved = move_stop(
                ex,
                &filters,
                pos,
                level,
                step,
                StopMove::Keep,
                notifier,
                &RETRY_DELAYS,
            )
            .await;
            if let Err(e) = moved {
                if e.contains(NO_STOP) || is_rate_limited(&e) {
                    return Err(e);
                }
                warn!("{symbol}: keep-profit stop not moved: {e}");
            }
        }
        if let Some(s) = snap.as_ref() {
            if lock_due(pos, s.rsi_14, params) {
                let file = crate::risk::state_dir_from_env().join(LOCK_FILE);
                if !lock_done(&file, pos) {
                    lock_position(ex, &filters, pos, params.lock_share, s.rsi_14, notifier).await?;
                    mark_locked(&file, pos);
                }
            }
        }
        let (Some(snap), Ok((_, signal))) = (snap.as_ref(), candles.as_ref()) else {
            return Ok(Traded::Nothing);
        };
        if decide(config.strategy, Some(pos), snap, signal, params) == Action::Close {
            close_position(ex, pos, "signal exit", false, notifier).await?;
            return Ok(Traded::Closed);
        }
        // Scale into the bot's own winner (PYRAMID_PARTS, off by default). The
        // position already has its slot, so only the pause and the halt block it.
        if let (true, false, Some(rule)) = (adds_allowed, synced, OwnPyramid::from_env()) {
            let locked = lock_done(&crate::risk::state_dir_from_env().join(LOCK_FILE), pos);
            if !locked {
                match own_pyramid_add(ex, &filters, pos, &rule, notifier, owned).await {
                    Err(e) if e.contains(NO_STOP) || is_rate_limited(&e) => return Err(e),
                    Err(e) => warn!("{symbol}: add not made: {e}"),
                    Ok(()) => {}
                }
            }
        }
        return Ok(Traded::Nothing);
    }

    target_gap_cleared(symbol);
    clear_locks(&crate::risk::state_dir_from_env().join(LOCK_FILE), symbol);
    own_pyramid_forget(symbol);
    // Flat: what is still resting belongs to a position that is gone, but
    // only when it was the bot's own. With no record the orders on a flat
    // pair are the owner's and stay.
    if let Some(recorded) = owned.side_of(symbol) {
        cancel_own_leftovers(ex, symbol, recorded).await?;
        clear_record(owned, symbol, notifier).await;
    }
    let (trend, signal) = candles?;
    let snap = snap.ok_or_else(|| {
        format!(
            "not enough history ({} trend, {} signal candles)",
            trend.len(),
            signal.len()
        )
    })?;
    if !entries_allowed {
        return Ok(Traded::Nothing);
    }
    let (short, stop) = match decide(config.strategy, None, &snap, &signal, params) {
        Action::OpenLong { stop } => (false, stop),
        Action::OpenShort { stop } => (true, stop),
        _ => return Ok(Traded::Nothing),
    };
    // One look per closed candle, while it is fresh (see ENTRY_CANDLES_FILE).
    let last_close = signal.last().map_or(0, |c| c.close_time);
    let age = now_ms().saturating_sub(last_close);
    let skip = if age > ENTRY_FRESH_MS {
        Some("is older than the entry window")
    } else if last_close
        <= entry_candles_load(&entry_candles_file())
            .get(symbol)
            .copied()
            .unwrap_or(0)
    {
        Some("was already used up (position held, or entered on it)")
    } else {
        None
    };
    if let Some(why) = skip {
        let poll_ms = config.poll_interval_secs * 1000;
        let label = if short { "SHORT" } else { "LONG" };
        // Loud once, on the first cycle past the window; quiet otherwise.
        if age > ENTRY_FRESH_MS && age < ENTRY_FRESH_MS + 2 * poll_ms {
            info!("{symbol}: {label} signal skipped: its candle {why} (closed {age} ms ago)");
        } else {
            debug!("{symbol}: {label} signal skipped: its candle {why} (closed {age} ms ago)");
        }
        return Ok(Traded::Nothing);
    }
    if params.entry_rsi_1h > 0.0 {
        let mut hours = ex.klines(symbol, "1h", 100).await?;
        let now = now_ms();
        hours.retain(|c| c.close_time <= now);
        let closes: Vec<f64> = hours.iter().map(|c| c.close).collect();
        let rsi = crate::indicators::rsi(&closes, 14)
            .last()
            .copied()
            .filter(|v| v.is_finite());
        if let Some(rsi) = rsi.filter(|r| hour_blocks(short, *r, params.entry_rsi_1h)) {
            info!(
                "{symbol}: {} signal held back: 1h RSI {rsi:.1} is already at an extreme",
                if short { "SHORT" } else { "LONG" }
            );
            return Ok(Traded::Nothing);
        }
    }
    // The stop distance was planned from the last closed candle, but the
    // order fills at the live price, and the same closed candle keeps
    // signalling for hours. Size and stop from the live price instead, with
    // the planned distance; no live price, no entry.
    let distance = (stop - snap.current_price).abs();
    let live = match ex.klines(symbol, "1m", 2).await {
        // The candle must be current too: a halted symbol or a lagging API
        // would otherwise hand back an old close as the live price. One from
        // the future (clock skew) is fine.
        Ok(c) => c
            .last()
            .filter(|c| now_ms().saturating_sub(c.open_time) <= LIVE_CANDLE_MAX_AGE_MS)
            .map(|c| c.close)
            .filter(|p| p.is_finite() && *p > 0.0),
        Err(e) if is_rate_limited(&e) => return Err(e),
        Err(e) => {
            info!("{symbol}: no live price ({e}); entry waits for the next cycle");
            return Ok(Traded::Nothing);
        }
    };
    let Some(live) = live else {
        info!("{symbol}: no live price; entry waits for the next cycle");
        return Ok(Traded::Nothing);
    };
    if (live - snap.current_price).abs() >= distance {
        info!(
            "{symbol}: signal no longer near its close: live {live:.2} against {:.2}, stop \
             distance {distance:.2}",
            snap.current_price
        );
        return Ok(Traded::Nothing);
    }
    let stop = if short {
        live + distance
    } else {
        live - distance
    };
    if stop <= 0.0 {
        info!("{symbol}: stop {stop:.2} from the live price is below zero; no entry");
        return Ok(Traded::Nothing);
    }
    let account = ex.account().await?;
    let plan = match plan_entry(
        short,
        live,
        stop,
        account.equity,
        account.available,
        risk_for_equity(
            account.equity,
            config.risk_per_trade,
            &parse_risk_steps(&std::env::var("RISK_STEPS").unwrap_or_default()),
        ),
        leverage,
        config.max_open_positions,
        &filters,
    ) {
        Ok(plan) => plan,
        Err(reason) => {
            info!(
                "{symbol}: {} signal skipped: {reason}",
                if short { "SHORT" } else { "LONG" }
            );
            return Ok(Traded::Nothing);
        }
    };
    if let Some(max_bps) = max_spread_bps() {
        let label = if short { "SHORT" } else { "LONG" };
        let (bid, ask) = match ex.book_ticker(symbol).await {
            Ok(book) => book,
            Err(e) if is_rate_limited(&e) => return Err(e),
            Err(e) => {
                warn!("{symbol}: {label} signal skipped: no order book ({e}); entry waits");
                return Ok(Traded::Nothing);
            }
        };
        match spread_bps(bid, ask) {
            None => {
                info!("{symbol}: {label} signal skipped: book unreadable (bid {bid}, ask {ask})");
                return Ok(Traded::Nothing);
            }
            Some(x) if x > max_bps => {
                info!("{symbol}: {label} signal skipped: spread {x:.1} bps is over {max_bps} bps");
                return Ok(Traded::Nothing);
            }
            Some(x) => info!("{symbol}: {label} entry: spread {x:.1} bps (limit {max_bps} bps)"),
        }
    }
    let with_target = params.trailing_stop_atr <= 0.0;
    // Recorded before the order goes out: a crash or an error from here on
    // leaves the pair marked, and the next cycle reconciles (flat clears it,
    // a position is managed as the bot's own).
    if let Err(e) = owned.mark(symbol, short, plan.quantity) {
        ownership_alert(
            notifier,
            &OWNED_UNSAVED_ALERTED,
            &format!(
                "\u{1f6a8} Ownership record not saved ({e}). No new entries until it can be written."
            ),
        )
        .await;
        return Ok(Traded::Nothing);
    }
    // The candle is used up before the order goes out; if that cannot be
    // written, no entry (it could repeat every cycle), and the record goes.
    if let Err(e) = entry_candle_use(symbol, last_close) {
        clear_record(owned, symbol, notifier).await;
        ownership_alert(
            notifier,
            &ENTRY_CANDLE_UNSAVED_ALERTED,
            &format!("\u{1f6a8} Entry candle not saved ({e}). No entry on {symbol} until it can be written."),
        )
        .await;
        return Ok(Traded::Nothing);
    }
    // The pair may have been skipped at startup, or the owner changed its
    // leverage in the app: the bot enters at its own. After the record, so a
    // record that cannot be written changes nothing on the account.
    if let Err(e) = ex.set_leverage(symbol, leverage).await {
        warn!("{symbol}: could not set leverage to {leverage}x: {e}");
    }
    if let Err(e) = open_position(
        ex,
        &filters,
        short,
        plan,
        stop,
        with_target,
        notifier,
        &RETRY_DELAYS,
    )
    .await
    {
        // A refused entry leaves nothing to manage: drop the record, or the
        // next cycle's flat branch would. If the read fails it does.
        if let Ok(after) = ex.positions().await {
            if !after.iter().any(|p| p.symbol == symbol && p.amount != 0.0) {
                clear_record(owned, symbol, notifier).await;
            }
        }
        return Err(e);
    }
    if OwnPyramid::from_env().is_some() {
        own_pyramid_start(ex, symbol, short, snap.atr_14).await;
    }
    Ok(Traded::Opened)
}

/// `MAX_SPREAD_BPS`: the widest bid/ask spread an entry may be made into.
/// Unset, empty, zero or invalid: no gate.
fn max_spread_bps() -> Option<f64> {
    std::env::var("MAX_SPREAD_BPS")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
}

/// Spread in basis points of the mid price; `None` for a book that cannot
/// be right (not finite or not positive, or crossed).
fn spread_bps(bid: f64, ask: f64) -> Option<f64> {
    if !(bid.is_finite() && ask.is_finite() && bid > 0.0 && ask > 0.0 && ask >= bid) {
        return None;
    }
    Some((ask - bid) / ((ask + bid) / 2.0) * 10_000.0)
}

/// The trend candles (newest may be forming) and the closed signal candles.
async fn closed_candles<E: FuturesExchange>(
    ex: &E,
    config: &Config,
    symbol: &str,
) -> Result<(Vec<Candle>, Vec<Candle>), String> {
    let trend = ex
        .klines(symbol, &config.trend_interval, TREND_LIMIT)
        .await?;
    let mut signal = ex
        .klines(symbol, &config.signal_interval, SIGNAL_LIMIT)
        .await?;
    let now = now_ms();
    signal.retain(|c| c.close_time <= now);
    Ok((trend, signal))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Action {
    Hold,
    Close,
    OpenLong { stop: f64 },
    OpenShort { stop: f64 },
}

/// What the strategy wants for this pair, given the position held (if any).
/// A long can only be closed by the long rules and a short by the short ones;
/// a flat pair tries the long side first.
fn decide(
    kind: StrategyKind,
    pos: Option<&FuturesPosition>,
    snap: &IndicatorSnapshot,
    signal: &[Candle],
    params: &StrategyParams,
) -> Action {
    match pos {
        Some(p) if p.is_short() => {
            if kind.evaluate_short(snap, signal, params) == ShortDecision::Cover {
                Action::Close
            } else {
                Action::Hold
            }
        }
        Some(_) => {
            if kind.evaluate("LIVE", snap, signal, params).signal == Signal::Sell {
                Action::Close
            } else {
                Action::Hold
            }
        }
        None => {
            let long = kind.evaluate("LIVE", snap, signal, params);
            if long.signal == Signal::Buy {
                return Action::OpenLong {
                    stop: long.stop_loss,
                };
            }
            match kind.evaluate_short(snap, signal, params) {
                ShortDecision::Enter { stop_loss } => Action::OpenShort { stop: stop_loss },
                _ => Action::Hold,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EntryPlan {
    quantity: f64,
}

/// Size an entry at `price` with its stop at `stop`, or say why not.
///
/// Risk is `risk_per_trade` of equity at the stop, capped by what the margin
/// can carry at `leverage`. That margin is one slot's share: equity split
/// over `slots` (MAX_OPEN_POSITIONS), so the first signal cannot take it all
/// and leave the next ones too small to trade. A size under the venue minimum is skipped rather
/// than rounded up: rounding up would risk more than configured. So is a
/// trade the venue would liquidate before its own stop.
#[allow(clippy::too_many_arguments)]
fn plan_entry(
    short: bool,
    price: f64,
    stop: f64,
    equity: f64,
    available: f64,
    risk_per_trade: f64,
    leverage: u32,
    slots: usize,
    filters: &SymbolFilters,
) -> Result<EntryPlan, String> {
    let distance = if short { stop - price } else { price - stop };
    if !(distance > 0.0 && distance.is_finite() && price > 0.0) {
        return Err(format!("stop {stop:.2} is on the wrong side of {price:.2}"));
    }
    let by_risk = equity * risk_per_trade / distance;
    let slot = available.min(equity / slots.max(1) as f64);
    let by_margin = MAX_NOTIONAL_FRACTION * f64::from(leverage) * slot / price;
    let quantity = filters.round_quantity(by_risk.min(by_margin));
    if let Err(e) = filters.check_order(quantity, price) {
        return Err(format!(
            "{e} (risk sizes {:.2}, margin allows {:.2}, smallest order {:.2})",
            by_risk * price,
            by_margin * price,
            filters.min_tradable_quantity(price) * price
        ));
    }
    if let Some(liq) = liquidation_price(price, quantity, equity, short) {
        if (short && stop >= liq) || (!short && stop <= liq) {
            return Err(format!(
                "stop {stop:.2} is beyond the liquidation price {liq:.2}"
            ));
        }
    }
    Ok(EntryPlan { quantity })
}

/// Where a lone cross-margin position of `quantity` would be liquidated: when
/// its loss eats the equity down to the maintenance margin. `None` when it
/// never can (a long whose price would have to go below zero).
fn liquidation_price(entry: f64, quantity: f64, equity: f64, short: bool) -> Option<f64> {
    if quantity <= 0.0 {
        return None;
    }
    let cushion = (equity - MAINT_MARGIN * entry * quantity) / quantity;
    if short {
        Some(entry + cushion)
    } else {
        Some(entry - cushion).filter(|p| *p > 0.0)
    }
}

/// Open, then protect. A position that cannot get a stop is closed again at
/// once: an unprotected leveraged position is the one outcome not allowed.
#[allow(clippy::too_many_arguments)]
async fn open_position<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    short: bool,
    plan: EntryPlan,
    stop: f64,
    with_target: bool,
    notifier: &Notifier,
    retry: &[Duration],
) -> Result<(), String> {
    let symbol = filters.symbol.as_str();
    let (open_side, close_side) = if short {
        (Side::Sell, Side::Buy)
    } else {
        (Side::Buy, Side::Sell)
    };
    let fill = ex
        .market_order(symbol, open_side, plan.quantity, false)
        .await?;
    let mut price = fill.average_price;
    // The order response can leave the average price at zero, and the
    // position can take a moment to show its entry: ask twice.
    for wait in [0, 1_000] {
        if price > 0.0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(wait)).await;
        price = ex
            .positions()
            .await?
            .iter()
            .find(|p| p.symbol == symbol)
            .map_or(0.0, |p| p.entry_price);
    }
    let label = if short { "SHORT" } else { "LONG" };

    // An unknown fill price cannot show the stop is on the wrong side; the
    // stop was planned from the live price, so it goes in.
    let stop_ok = price <= 0.0 || if short { stop > price } else { stop < price };
    let stop_price = round_away(filters, stop, short);
    let placed = if stop_ok {
        with_retries(retry, &format!("{symbol} stop"), || {
            ex.place_trigger(symbol, close_side, TriggerKind::Stop, stop_price)
        })
        .await
    } else {
        Err(format!(
            "filled at {price:.2}, already past the stop {stop:.2}"
        ))
    };
    if let Err(e) = placed {
        let undo = with_retries(retry, &format!("{symbol} close"), || {
            ex.market_order(symbol, close_side, fill.filled_quantity, true)
        })
        .await;
        let _ = cancel_own_leftovers(ex, symbol, short).await;
        let msg = format!(
            "\u{1f6a8} *{symbol}* {label} opened but no stop could be placed ({e}). {}",
            match &undo {
                Ok(_) => "Closed it again.".to_string(),
                Err(u) => format!("Closing it FAILED too ({u}): close it by hand now."),
            }
        );
        error!("{msg}");
        notifier.send(&msg).await;
        return Err(format!("{symbol}: entry undone, no stop: {e}"));
    }

    let risk = (price - stop).abs();
    let target = if short {
        price - REWARD_RISK * risk
    } else {
        price + REWARD_RISK * risk
    };
    let target_price = round_away(filters, target, !short);
    if !with_target {
        let msg = format!(
            "{} *{symbol}* {label} `{}` @ `{price:.2}`\nStop `{stop_price}` \u{b7} Trailing stop, no fixed target",
            if short { "\u{1f53b}" } else { "\u{1f53a}" },
            fill.filled_quantity
        );
        info!("{msg}");
        notifier.send(&msg).await;
        return Ok(());
    }
    if let Err(e) = ex
        .place_trigger(symbol, close_side, TriggerKind::TakeProfit, target_price)
        .await
    {
        warn!("{symbol}: target not placed ({e}); the stop still protects the position");
        notifier
            .send(&format!(
                "\u{26a0}\u{fe0f} *{symbol}* target not placed: `{e}`. The stop is in place."
            ))
            .await;
    }
    let msg = format!(
        "{} *{symbol}* {label} `{}` @ `{price:.2}`\nStop `{stop_price}` \u{b7} Target `{target_price}`",
        if short { "\u{1f53b}" } else { "\u{1f53a}" },
        fill.filled_quantity
    );
    info!("{msg}");
    notifier.send(&msg).await;
    Ok(())
}

/// Close all of `pos` at market and clear its resting orders: every order on
/// the pair with `everything` (FORCE_CLOSE), otherwise only the bot's own
/// close-position orders on that side.
async fn close_position<E: FuturesExchange>(
    ex: &E,
    pos: &FuturesPosition,
    reason: &str,
    everything: bool,
    notifier: &Notifier,
) -> Result<(), String> {
    let side = if pos.is_short() {
        Side::Buy
    } else {
        Side::Sell
    };
    let fill = ex
        .market_order(&pos.symbol, side, pos.amount.abs(), true)
        .await?;
    if everything {
        ex.cancel_all(&pos.symbol).await?;
    } else {
        cancel_own_leftovers(ex, &pos.symbol, pos.is_short()).await?;
    }
    let price = if fill.average_price > 0.0 {
        fill.average_price
    } else {
        pos.mark_price
    };
    // Signed amount: a short gains when price falls.
    let pnl = (price - pos.entry_price) * pos.amount;
    let msg = format!(
        "{} *{}* {} closed ({reason}) @ `{price:.2}`\nEntry `{:.2}` \u{b7} PnL `{pnl:+.2}` before fees",
        if pnl >= 0.0 { "\u{1f7e2}" } else { "\u{1f534}" },
        pos.symbol,
        if pos.is_short() { "SHORT" } else { "LONG" },
        pos.entry_price
    );
    info!("{msg}");
    notifier.send(&msg).await;
    Ok(())
}

/// Give `pos` a stop if it has none on its closing side: `stop_atr` x `atr`
/// from the mark (the distance the position was sized for), 2 % without a
/// usable ATR, and never beyond `EMERGENCY_STOP_LIQ_SHARE` of the way to
/// the liquidation price. Retried like the stop of a new entry; if it still
/// fails the error starts with `NO_STOP`.
async fn ensure_stop<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    pos: &FuturesPosition,
    atr: Option<f64>,
    stop_atr: f64,
    notifier: &Notifier,
    retry: &[Duration],
) -> Result<(), String> {
    let close_side = if pos.is_short() {
        Side::Buy
    } else {
        Side::Sell
    };
    let orders = ex.trigger_orders(&pos.symbol).await?;
    if orders
        .iter()
        .any(|o| o.kind == Some(TriggerKind::Stop) && o.side == close_side)
    {
        return Ok(());
    }
    let mark = if pos.mark_price > 0.0 {
        pos.mark_price
    } else {
        pos.entry_price
    };
    let mut distance = atr
        .filter(|a| a.is_finite() && *a > 0.0)
        .map_or(mark * EMERGENCY_STOP_FRACTION, |a| stop_atr * a)
        .min(mark * 0.5);
    // A liquidation price on the losing side of the mark is a hard limit: a
    // stop beyond it would never fill before the venue closes the position.
    let liq = pos.liquidation_price;
    if liq > 0.0
        && if pos.is_short() {
            liq > mark
        } else {
            liq < mark
        }
    {
        distance = distance.min(EMERGENCY_STOP_LIQ_SHARE * (mark - liq).abs());
    }
    let stop = if pos.is_short() {
        mark + distance
    } else {
        mark - distance
    };
    let stop = round_away(filters, stop, pos.is_short());
    with_retries(retry, &format!("{} emergency stop", pos.symbol), || {
        ex.place_trigger(&pos.symbol, close_side, TriggerKind::Stop, stop)
    })
    .await
    .map_err(|e| format!("{NO_STOP}: position has no stop and placing one failed: {e}"))?;
    let msg = format!(
        "\u{1f6e1}\u{fe0f} *{}* had no stop; placed one at `{stop}` (mark `{mark:.2}`)",
        pos.symbol
    );
    warn!("{msg}");
    notifier.send(&msg).await;
    Ok(())
}

/// Give `pos` its 2R target back if it has a stop but no target on its
/// closing side: the placement failed at entry, or the order has gone.
///
/// The target is derived as at entry, from the entry price and the distance
/// to the stop. That only holds while the stop still shows the original
/// risk. A stop at or past the entry (the break-even rule, or the owner) says
/// nothing about it, and nothing else recorded it, so the position is then
/// left without a target rather than given a guessed one, and the owner is
/// told once. Any order on the closing side that could be a target counts as
/// one, so an order the owner placed by hand is never doubled or replaced.
///
/// Only a rate limit is returned as an error. Any other refusal is reported
/// once and the cycle goes on: the stop still protects the position.
async fn ensure_target<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    pos: &FuturesPosition,
    notifier: &Notifier,
) -> Result<(), String> {
    let short = pos.is_short();
    let close_side = if short { Side::Buy } else { Side::Sell };
    let entry = pos.entry_price;
    let in_profit = |p: f64| p > 0.0 && if short { p < entry } else { p > entry };
    let orders: Vec<TriggerOrder> = ex
        .trigger_orders(&pos.symbol)
        .await?
        .into_iter()
        .filter(|o| o.side == close_side)
        .collect();
    let has_target = orders.iter().any(|o| match o.kind {
        Some(TriggerKind::TakeProfit) => true,
        Some(TriggerKind::Stop) => false,
        // A type the bot never places (a limit take-profit, say): the
        // owner's, and a target if it triggers in profit.
        None => in_profit(o.trigger_price),
    });
    if has_target {
        target_gap_cleared(&pos.symbol);
        return Ok(());
    }
    let stops: Vec<f64> = orders
        .iter()
        .filter(|o| o.kind == Some(TriggerKind::Stop))
        .map(|o| o.trigger_price)
        .collect();
    if stops.is_empty() {
        // No stop to measure from; `ensure_stop` comes first and reports it.
        return Ok(());
    }
    let unknown = |why: &str| {
        format!(
            "\u{26a0}\u{fe0f} *{}* has no target and none was placed: {why}. Place one by hand \
             if you want one; the stop is in place.",
            pos.symbol
        )
    };
    let risk = stops
        .iter()
        .map(|stop| if short { stop - entry } else { entry - stop })
        .fold(f64::INFINITY, f64::min);
    if !(risk > 0.0 && risk.is_finite() && entry > 0.0) {
        let why = "the stop is at or past the entry, so the original risk is not known";
        return report_target_gap(&pos.symbol, &unknown(why), notifier).await;
    }
    let target = if short {
        entry - REWARD_RISK * risk
    } else {
        entry + REWARD_RISK * risk
    };
    let target_price = round_away(filters, target, !short);
    let passed = if short {
        pos.mark_price <= target_price
    } else {
        pos.mark_price >= target_price
    };
    if target_price <= 0.0 || (pos.mark_price > 0.0 && passed) {
        let why = format!(
            "the 2R level `{target_price}` is not ahead of the mark price `{:.2}`",
            pos.mark_price
        );
        return report_target_gap(&pos.symbol, &unknown(&why), notifier).await;
    }
    match ex
        .place_trigger(
            &pos.symbol,
            close_side,
            TriggerKind::TakeProfit,
            target_price,
        )
        .await
    {
        Ok(_) => {
            target_gap_cleared(&pos.symbol);
            let msg = format!(
                "\u{1f3af} *{}* had no target; placed one at `{target_price}` (2R from entry \
                 `{entry:.2}`)",
                pos.symbol
            );
            warn!("{msg}");
            notifier.send(&msg).await;
            Ok(())
        }
        Err(e) if is_rate_limited(&e) => Err(e),
        Err(e) => {
            let why = format!("the venue refused `{target_price}` (`{e}`)");
            report_target_gap(&pos.symbol, &unknown(&why), notifier).await
        }
    }
}

/// Say that `symbol` is left without a target, the first time only.
async fn report_target_gap(symbol: &str, msg: &str, notifier: &Notifier) -> Result<(), String> {
    let first = TARGET_GAP_REPORTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(symbol.to_string());
    if first {
        warn!("{msg}");
        notifier.send(msg).await;
    }
    Ok(())
}

fn target_gap_cleared(symbol: &str) {
    TARGET_GAP_REPORTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(symbol);
}

/// The break-even rule: replace a stop that would still lose money with one
/// at the entry price. The old stop is cancelled first, because the venue
/// refuses a second close-position stop; `ensure_stop` covers a crash in
/// between on the next cycle. A stop already at or past the
/// entry (one the owner moved by hand, say) is left alone.
///
/// Both the new stop and, failing that, putting the old one back are retried
/// like the stop of a new entry. If neither goes in, the position has no stop
/// and the error starts with `NO_STOP`.
async fn move_stop_to_entry<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    pos: &FuturesPosition,
    notifier: &Notifier,
    retry: &[Duration],
) -> Result<(), String> {
    move_stop(
        ex,
        filters,
        pos,
        pos.entry_price,
        0.0,
        StopMove::BreakEven,
        notifier,
        retry,
    )
    .await
}

/// Trailing stop moves smaller than this many ATR wait for a bigger one, so
/// the stop is not replaced every cycle for a tick.
const TRAIL_MIN_STEP_ATR: f64 = 0.1;

/// Where a trailing stop `k` ATR behind `mark` sits.
fn trailing_level(short: bool, mark: f64, atr: f64, k: f64) -> f64 {
    if short {
        mark + k * atr
    } else {
        mark - k * atr
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum StopMove {
    BreakEven,
    Trail,
    Keep,
}

/// `KEEP_PROFIT_PCT` and `KEEP_FROM_ROI_PCT` (owner, 2026-12-05): once a
/// position is at least `from_roi` % up on its margin, the stop keeps
/// `keep` % of the gain at the mark. The stop only tightens, so this keeps a
/// share of the best gain seen.
#[derive(Debug, Clone, Copy, PartialEq)]
struct KeepProfit {
    keep: f64,
    from_roi: f64,
}

impl KeepProfit {
    fn from_env() -> Self {
        let get = |k: &str| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
        };
        Self {
            keep: get("KEEP_PROFIT_PCT").clamp(0.0, 99.0) / 100.0,
            from_roi: get("KEEP_FROM_ROI_PCT").max(0.0),
        }
    }
}

/// The stop level that keeps the configured share of the gain at the mark,
/// or `None` when the rule is off or the position is not far enough up.
fn keep_level(pos: &FuturesPosition, leverage: f64, rule: &KeepProfit) -> Option<f64> {
    if rule.keep <= 0.0 || pos.entry_price <= 0.0 || pos.mark_price <= 0.0 {
        return None;
    }
    let gain = if pos.is_short() {
        pos.entry_price - pos.mark_price
    } else {
        pos.mark_price - pos.entry_price
    };
    if gain <= 0.0 || gain / pos.entry_price * leverage * 100.0 < rule.from_roi {
        return None;
    }
    Some(if pos.is_short() {
        pos.entry_price - rule.keep * gain
    } else {
        pos.entry_price + rule.keep * gain
    })
}

/// Tighten the stop to `level` when every stop on the closing side is
/// looser than it by more than `min_step`; a stop never loosens. Binance
/// allows one close-position stop per side (-4130 otherwise), so the old one
/// goes first; if the new one is then refused, the old level is put back
/// before the error is reported.
#[allow(clippy::too_many_arguments)]
async fn move_stop<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    pos: &FuturesPosition,
    level: f64,
    min_step: f64,
    what: StopMove,
    notifier: &Notifier,
    retry: &[Duration],
) -> Result<(), String> {
    let short = pos.is_short();
    let close_side = if short { Side::Buy } else { Side::Sell };
    if !(level.is_finite() && level > 0.0) {
        return Ok(());
    }
    // A trailing level on the wrong side of the mark would fire at once.
    if what != StopMove::BreakEven
        && (pos.mark_price <= 0.0
            || if short {
                level <= pos.mark_price
            } else {
                level >= pos.mark_price
            })
    {
        return Ok(());
    }
    let stops: Vec<TriggerOrder> = ex
        .trigger_orders(&pos.symbol)
        .await?
        .into_iter()
        .filter(|o| o.kind == Some(TriggerKind::Stop) && o.side == close_side)
        .collect();
    // Normally `ensure_stop` has placed one first. A trail never adds a
    // stop of its own; break-even places one at the entry, as it always has.
    if stops.is_empty() && what != StopMove::BreakEven {
        return Ok(());
    }
    let tight_enough = |p: f64| {
        if short {
            p <= level + min_step
        } else {
            p >= level - min_step
        }
    };
    if stops.iter().any(|o| tight_enough(o.trigger_price)) {
        return Ok(());
    }
    // Rounded toward profit: down for a short, up for a long.
    let stop = round_away(filters, level, !short);
    let label = match what {
        StopMove::BreakEven => "break-even",
        StopMove::Trail => "trailing",
        StopMove::Keep => "keep-profit",
    };
    for old in &stops {
        ex.cancel_trigger(&pos.symbol, old.id)
            .await
            .map_err(|e| format!("{label}: old stop {} not cancelled: {e}", old.id))?;
    }
    let placed = with_retries(retry, &format!("{} {label} stop", pos.symbol), || {
        ex.place_trigger(&pos.symbol, close_side, TriggerKind::Stop, stop)
    })
    .await;
    if let Err(e) = placed {
        let Some(old) = stops.first() else {
            return Err(format!(
                "{NO_STOP}: {label} stop not placed: {e}; there was no old stop"
            ));
        };
        let restored = with_retries(retry, &format!("{} old stop", pos.symbol), || {
            ex.place_trigger(
                &pos.symbol,
                close_side,
                TriggerKind::Stop,
                old.trigger_price,
            )
        })
        .await;
        return Err(match restored {
            Ok(_) => format!(
                "{label} stop not placed: {e}; old stop {} restored",
                old.trigger_price
            ),
            Err(r) => format!(
                "{NO_STOP}: {label} stop not placed: {e}; old stop {} NOT RESTORED: {r}",
                old.trigger_price
            ),
        });
    }
    match what {
        StopMove::BreakEven => {
            let msg = format!(
                "\u{1f512} *{}* stop moved to entry `{stop}` (mark `{:.2}`)",
                pos.symbol, pos.mark_price
            );
            info!("{msg}");
            notifier.send(&msg).await;
        }
        // Every few cycles while a trade runs: the log, not Telegram.
        StopMove::Trail => info!(
            "{}: trailing stop moved to {stop} (mark {:.2})",
            pos.symbol, pos.mark_price
        ),
        StopMove::Keep => info!(
            "{}: keep-profit stop moved to {stop} (mark {:.2})",
            pos.symbol, pos.mark_price
        ),
    }
    Ok(())
}

/// Positions the lock rule has already sold its share of, as
/// `SYMBOL@entry` lines, so a restart does not sell a second share.
const LOCK_FILE: &str = "lock-state.txt";

/// The lock rule (`LOCK_RSI`, `LOCK_PCT`): with the daily RSI(14) below
/// `lock_rsi` on a short (above 100 minus it on a long) and the position in
/// profit at the mark, sell `lock_share` of it once. Lab, 2 years: at 15 and
/// half, a small gain on both four and ten pairs in and out of sample.
fn lock_due(pos: &FuturesPosition, rsi: f64, params: &StrategyParams) -> bool {
    if params.lock_rsi <= 0.0 || params.lock_share <= 0.0 || !rsi.is_finite() {
        return false;
    }
    let short = pos.is_short();
    let extreme = if short {
        rsi < params.lock_rsi
    } else {
        rsi > 100.0 - params.lock_rsi
    };
    let in_profit = pos.mark_price > 0.0
        && if short {
            pos.mark_price < pos.entry_price
        } else {
            pos.mark_price > pos.entry_price
        };
    extreme && in_profit
}

fn lock_key(pos: &FuturesPosition) -> String {
    format!("{}@{}", pos.symbol, pos.entry_price)
}

fn lock_done(file: &std::path::Path, pos: &FuturesPosition) -> bool {
    let key = lock_key(pos);
    std::fs::read_to_string(file)
        .map(|s| s.lines().any(|l| l == key))
        .unwrap_or(false)
}

fn mark_locked(file: &std::path::Path, pos: &FuturesPosition) {
    let mut lines: Vec<String> = std::fs::read_to_string(file)
        .map(|s| s.lines().map(String::from).collect())
        .unwrap_or_default();
    lines.push(lock_key(pos));
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(file, lines.join("\n") + "\n") {
        warn!(
            "lock state not saved ({e}); a restart may lock {} again",
            pos.symbol
        );
    }
}

/// A flat pair forgets its lock, so its next position can lock again.
fn clear_locks(file: &std::path::Path, symbol: &str) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    let prefix = format!("{symbol}@");
    let kept: Vec<&str> = text.lines().filter(|l| !l.starts_with(&prefix)).collect();
    if kept.len() != text.lines().count() {
        let _ = std::fs::write(
            file,
            kept.join("\n") + if kept.is_empty() { "" } else { "\n" },
        );
    }
}

/// Sell `share` of `pos` at market, reduce-only. A share too small to trade
/// is skipped (and counts as done): the stop and trail still manage it all.
async fn lock_position<E: FuturesExchange>(
    ex: &E,
    filters: &SymbolFilters,
    pos: &FuturesPosition,
    share: f64,
    rsi: f64,
    notifier: &Notifier,
) -> Result<(), String> {
    let quantity = filters.round_quantity(pos.amount.abs() * share.min(1.0));
    if quantity <= 0.0 || filters.check_order(quantity, pos.mark_price).is_err() {
        info!(
            "{}: lock skipped, {quantity} is below the venue minimum",
            pos.symbol
        );
        return Ok(());
    }
    let side = if pos.is_short() {
        Side::Buy
    } else {
        Side::Sell
    };
    ex.market_order(&pos.symbol, side, quantity, true).await?;
    let msg = format!(
        "\u{1f510} *{}* locked {:.0} % at RSI `{rsi:.1}` (mark `{:.2}`, entry `{:.2}`); the rest rides the trail",
        pos.symbol,
        share * 100.0,
        pos.mark_price,
        pos.entry_price
    );
    info!("{msg}");
    notifier.send(&msg).await;
    Ok(())
}

/// `RISK_STEPS`: lower risk as the futures equity grows, as
/// `equity:percent` pairs ("1000:35,2500:30"). Below the first step the risk
/// is `RISK_PER_TRADE_PCT`; at or above a step, that step's percent. Bad
/// entries are skipped.
fn parse_risk_steps(text: &str) -> Vec<(f64, f64)> {
    let mut steps: Vec<(f64, f64)> = text
        .split(',')
        .filter_map(|part| {
            let (eq, pct) = part.trim().split_once(':')?;
            let eq = eq.trim().parse::<f64>().ok()?;
            let pct = pct.trim().parse::<f64>().ok()?;
            (eq.is_finite() && pct.is_finite() && eq > 0.0 && pct > 0.0 && pct <= 100.0)
                .then_some((eq, pct / 100.0))
        })
        .collect();
    steps.sort_by(|a, b| a.0.total_cmp(&b.0));
    steps
}

fn risk_for_equity(equity: f64, base: f64, steps: &[(f64, f64)]) -> f64 {
    steps
        .iter()
        .rev()
        .find(|(at, _)| equity >= *at)
        .map_or(base, |(_, risk)| *risk)
}

/// 1h timing (`ENTRY_RSI_1H`): no short while the last closed hour's RSI(14)
/// is under the limit, no long while it is over 100 minus it. The 4h
/// breakout is checked again next cycle, so a held-back entry can still come.
/// Lab, 2 years, at 25: better on four and ten pairs in and out of sample,
/// lower drawdowns, a third fewer trades.
fn hour_blocks(short: bool, rsi_1h: f64, limit: f64) -> bool {
    if short {
        rsi_1h < limit
    } else {
        rsi_1h > 100.0 - limit
    }
}

/// `PAUSE_ENTRIES=true`: the owner wants no new positions. Open ones are
/// still managed (stop, break-even, trail, signal exit) and the wallet rules
/// still run.
/// `WATCH_ONLY=true` (owner, 2026-12-07): follow the pairs and send a
/// Telegram alert when the strategy signals, but place, move and cancel
/// nothing, so the owner's own trades on these pairs are left alone.
fn watch_only() -> bool {
    std::env::var("WATCH_ONLY")
        .map(|v| v.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// The signal candle each pair was last alerted for, so one signal sends
/// one alert (a restart may send it once more).
static ALERTED: Mutex<BTreeSet<(String, u64)>> = Mutex::new(BTreeSet::new());

fn first_alert(symbol: &str, candle_close: u64) -> bool {
    let mut seen = ALERTED.lock().unwrap_or_else(|e| e.into_inner());
    seen.insert((symbol.to_string(), candle_close))
}

/// The alert text for an entry signal: side, price, the strategy's stop and
/// how far it is, and whether the 1h timing rule would hold it back.
#[allow(clippy::too_many_arguments)]
fn watch_alert(
    symbol: &str,
    short: bool,
    price: f64,
    stop: f64,
    rsi_1h: Option<f64>,
    gate: f64,
    equity: f64,
    risk: f64,
    leverage: u32,
    open: &[OpenNote],
) -> String {
    let coin = symbol.trim_end_matches("USDC");
    let side = if short {
        "SHORT \u{1f53b}"
    } else {
        "LONG \u{1f53a}"
    };
    let target = if short {
        price - REWARD_RISK * (stop - price)
    } else {
        price + REWARD_RISK * (price - stop)
    };
    let timing = match rsi_1h {
        Some(r) if gate > 0.0 && hour_blocks(short, r, gate) => "\u{23f3} vent på sprett",
        Some(_) => "\u{2705} timing ok",
        None => "",
    };
    let mut msg = format!(
        "\u{1f440} *{coin}* {side} `{price:.2}`\nSL `{stop:.2}` ({:.1} %) \u{b7} mål `{target:.2}` \u{b7} {timing}",
        (stop - price).abs() / price * 100.0
    );
    let (margin, lev) = big_style();
    let total_open: f64 = open.iter().map(|o| o.notional).sum();
    if equity > 0.0 && margin > 0.0 && lev > 0.0 {
        let notional = margin * lev;
        // Cross margin: the whole equity backs every position. Counting the
        // open ones as moving against us too is the cautious reading.
        let total = notional + total_open;
        let liq = (equity - MAINT_MARGIN * total) / total;
        if liq > 0.0 {
            let stop_dist = 0.8 * liq;
            let big_stop = if short {
                price * (1.0 + stop_dist)
            } else {
                price * (1.0 - stop_dist)
            };
            msg.push_str(&format!(
                "\nStor: `{notional:.0}` ({margin:.0} @{lev:.0}x) \u{b7} SL `{big_stop:.2}` \u{b7} tap `{:.0}`",
                notional * stop_dist
            ));
        }
    } else if equity > 0.0 && risk > 0.0 {
        let notional = equity * risk * price / (stop - price).abs();
        msg.push_str(&format!(
            "\nStørrelse: `{notional:.0}` @{leverage}x \u{b7} tap `{:.0}`",
            equity * risk
        ));
    }
    for o in open {
        let sl = o
            .stop
            .map_or("ingen SL".to_string(), |p| format!("SL {p:.0}"));
        msg.push_str(&format!(
            "\nÅpent: {} {} {:.0} \u{b7} {sl} \u{b7} likv {:.0}",
            o.symbol.trim_end_matches("USDC"),
            o.side,
            o.notional,
            o.liquidation
        ));
    }
    msg
}

/// One of the owner's open positions, as an alert lists it.
#[derive(Debug, Clone, PartialEq)]
struct OpenNote {
    symbol: String,
    side: &'static str,
    notional: f64,
    stop: Option<f64>,
    liquidation: f64,
}

async fn open_notes<E: FuturesExchange>(ex: &E) -> Result<Vec<OpenNote>, String> {
    let mut notes = Vec::new();
    for p in ex
        .positions()
        .await?
        .into_iter()
        .filter(|p| p.amount != 0.0)
    {
        let closing = if p.is_short() { Side::Buy } else { Side::Sell };
        let stop = ex
            .trigger_orders(&p.symbol)
            .await?
            .into_iter()
            .filter(|o| o.kind == Some(TriggerKind::Stop) && o.side == closing)
            .map(|o| o.trigger_price)
            .reduce(|a, b| if p.is_short() { a.min(b) } else { a.max(b) });
        notes.push(OpenNote {
            side: if p.is_short() { "SHORT" } else { "LONG" },
            notional: p.amount.abs() * p.mark_price,
            stop,
            liquidation: p.liquidation_price,
            symbol: p.symbol,
        });
    }
    Ok(notes)
}

/// `WATCH_MARGIN` and `WATCH_LEVERAGE` (owner, 2026-12-07: «go big»): the
/// owner's own sizing, shown beside the strategy's. Off when either is 0.
fn big_style() -> (f64, f64) {
    let get = |k: &str| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(0.0)
    };
    (get("WATCH_MARGIN"), get("WATCH_LEVERAGE"))
}

async fn watch_symbol<E: FuturesExchange>(
    ex: &E,
    config: &Config,
    leverage: u32,
    symbol: &str,
    notifier: &Notifier,
    params: &StrategyParams,
) -> Result<(), String> {
    let (trend, signal) = closed_candles(ex, config, symbol).await?;
    let Some(last) = signal.last() else {
        return Ok(());
    };
    let Some(snap) = strategy::compute_indicators(&trend, &signal, last.close) else {
        return Ok(());
    };
    let (short, stop) = match decide(config.strategy, None, &snap, &signal, params) {
        Action::OpenLong { stop } => (false, stop),
        Action::OpenShort { stop } => (true, stop),
        _ => return Ok(()),
    };
    if !first_alert(symbol, last.close_time) {
        return Ok(());
    }
    let mut hours = ex.klines(symbol, "1h", 100).await?;
    let now = now_ms();
    hours.retain(|c| c.close_time <= now);
    let closes: Vec<f64> = hours.iter().map(|c| c.close).collect();
    let rsi = crate::indicators::rsi(&closes, 14)
        .last()
        .copied()
        .filter(|v| v.is_finite());
    let equity = ex.account().await.map_or(0.0, |a| a.equity);
    let risk = risk_for_equity(
        equity,
        config.risk_per_trade,
        &parse_risk_steps(&std::env::var("RISK_STEPS").unwrap_or_default()),
    );
    let msg = watch_alert(
        symbol,
        short,
        snap.current_price,
        stop,
        rsi,
        params.entry_rsi_1h,
        equity,
        risk,
        leverage,
        &open_notes(ex).await.unwrap_or_default(),
    );
    info!("{msg}");
    notifier.send(&msg).await;
    Ok(())
}

/// Watch mode: the owner's own positions and their stop and target orders,
/// written each cycle to `book.md` in the state directory for the status
/// report, so they can be checked without screenshots. Read only.
/// Watch mode's one write (owner, 2026-12-07: «flytte SL kan den gjøre»):
/// on his own positions the stop is moved, tightening only, to the entry
/// once the price is `WATCH_BE_PCT` his way, and from `WATCH_KEEP_FROM_PCT`
/// it keeps `WATCH_KEEP_PCT` of the gain. Nothing is opened or closed, his
/// target is not touched, and a position without a stop gets none here.
#[derive(Debug, Clone, Copy, PartialEq)]
struct StopGuard {
    breakeven_pct: f64,
    keep_from_pct: f64,
    keep_share: f64,
}

impl StopGuard {
    fn from_env() -> Self {
        let get = |k: &str| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(0.0)
        };
        Self {
            breakeven_pct: get("WATCH_BE_PCT"),
            keep_from_pct: get("WATCH_KEEP_FROM_PCT"),
            keep_share: get("WATCH_KEEP_PCT").min(99.0) / 100.0,
        }
    }
}

/// Where the guard wants the stop, or `None` while the trade is not far
/// enough in profit.
fn guard_level(p: &FuturesPosition, g: &StopGuard) -> Option<f64> {
    if p.entry_price <= 0.0 || p.mark_price <= 0.0 {
        return None;
    }
    let gain = if p.is_short() {
        p.entry_price - p.mark_price
    } else {
        p.mark_price - p.entry_price
    };
    let pct = gain / p.entry_price * 100.0;
    let keep = if g.keep_share > 0.0 && g.keep_from_pct > 0.0 && pct >= g.keep_from_pct {
        g.keep_share * gain
    } else if g.breakeven_pct > 0.0 && pct >= g.breakeven_pct {
        0.0
    } else {
        return None;
    };
    Some(if p.is_short() {
        p.entry_price - keep
    } else {
        p.entry_price + keep
    })
}

async fn guard_stops<E: FuturesExchange>(
    ex: &E,
    notifier: &Notifier,
    skip: &BTreeSet<String>,
) -> Result<(), String> {
    let g = StopGuard::from_env();
    if g.breakeven_pct <= 0.0 && g.keep_from_pct <= 0.0 {
        return Ok(());
    }
    for p in ex
        .positions()
        .await?
        .into_iter()
        .filter(|p| p.amount != 0.0 && !skip.contains(&p.symbol))
    {
        let Some(level) = guard_level(&p, &g) else {
            continue;
        };
        let filters = ex.filters(&p.symbol).await?;
        // Moves under 0.1 % of the price wait for a bigger one.
        let step = 0.001 * p.mark_price;
        move_stop(
            ex,
            &filters,
            &p,
            level,
            step,
            StopMove::Keep,
            notifier,
            &RETRY_DELAYS,
        )
        .await?;
    }
    Ok(())
}

/// Scaling into the owner's winners (owner, 2026-12-07, «gjør det du
/// anbefaler»): each time a position has gone `WATCH_PYRAMID_STEP_PCT` further
/// his way since its entry or the last add, the bot adds to it at market,
/// `WATCH_PYRAMID_SHARE` of the most the account carries with liquidation at
/// least `WATCH_PYRAMID_LIQ_PCT` away, at most `WATCH_PYRAMID_MAX` times, and
/// moves the stop to the new average entry so the whole position cannot end
/// in a loss. Never against him, never a new position.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pyramid {
    step_pct: f64,
    max_adds: u32,
    share: f64,
    liq_pct: f64,
    /// `WATCH_PYRAMID_RETRACE_PCT` (owner, 2026-12-08, Aleks' advice): once the
    /// step is made, wait for a bounce of this many percent off the extreme and
    /// add into it. 0 adds at the step itself.
    retrace_pct: f64,
}

impl Pyramid {
    fn from_env() -> Option<Self> {
        let get = |k: &str| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
        };
        Some(Self {
            step_pct: get("WATCH_PYRAMID_STEP_PCT")?,
            max_adds: get("WATCH_PYRAMID_MAX")? as u32,
            share: get("WATCH_PYRAMID_SHARE").unwrap_or(0.5).min(1.0),
            liq_pct: get("WATCH_PYRAMID_LIQ_PCT").unwrap_or(5.0),
            retrace_pct: get("WATCH_PYRAMID_RETRACE_PCT").unwrap_or(0.0),
        })
    }
}

/// The largest add (USDC notional, in steps of 50) at `mark` that keeps a
/// cross-margin liquidation at least `liq_pct` beyond the mark and beyond the
/// new average entry, with `equity` (unrealised P&L included) behind it.
fn max_add(short: bool, qty: f64, entry: f64, mark: f64, equity: f64, liq_pct: f64) -> f64 {
    let mut best = 0.0;
    let mut add = 50.0;
    while add <= 1_000_000.0 {
        let dq = add / mark;
        let total = qty + dq;
        let avg = (qty * entry + dq * mark) / total;
        let cushion = (equity - MAINT_MARGIN * total * mark) / total;
        let liq = if short {
            mark + cushion
        } else {
            mark - cushion
        };
        let room = if short {
            liq / mark - 1.0
        } else {
            1.0 - liq / mark
        } * 100.0;
        let beyond_avg = if short { liq > avg } else { liq < avg };
        if cushion <= 0.0 || room < liq_pct || !beyond_avg {
            break;
        }
        best = add;
        add += 50.0;
    }
    best
}

const PYRAMID_FILE: &str = "pyramid-state.txt";

/// `SYMBOL SIDE adds reference_price` per position, so a restart neither
/// forgets an add nor repeats one.
/// Symbol, side, adds made, reference price (entry, or the swing extreme of
/// the last add), and the best price seen since.
type PyramidRow = (String, String, u32, f64, f64);

fn pyramid_state(file: &std::path::Path) -> Vec<PyramidRow> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let symbol = it.next()?.to_string();
            let side = it.next()?.to_string();
            let adds = it.next()?.parse().ok()?;
            let reference: f64 = it.next()?.parse().ok()?;
            let best = it.next().and_then(|v| v.parse().ok()).unwrap_or(reference);
            Some((symbol, side, adds, reference, best))
        })
        .collect()
}

fn save_pyramid_state(file: &std::path::Path, rows: &[PyramidRow]) {
    let text: String = rows
        .iter()
        .map(|(s, d, n, r, b)| format!("{s} {d} {n} {r} {b}\n"))
        .collect();
    if let Err(e) = std::fs::write(file, text) {
        warn!("{}: {e}", file.display());
    }
}

async fn pyramid<E: FuturesExchange>(
    ex: &E,
    notifier: &Notifier,
    skip: &BTreeSet<String>,
) -> Result<(), String> {
    let Some(rule) = Pyramid::from_env() else {
        return Ok(());
    };
    let file = crate::risk::state_dir_from_env().join(PYRAMID_FILE);
    let positions: Vec<FuturesPosition> = ex
        .positions()
        .await?
        .into_iter()
        .filter(|p| p.amount != 0.0 && !skip.contains(&p.symbol))
        .collect();
    let mut rows = pyramid_state(&file);
    // Forget positions that are gone or turned around.
    rows.retain(|(s, d, _, _, _)| {
        positions
            .iter()
            .any(|p| &p.symbol == s && (if p.is_short() { "SHORT" } else { "LONG" }) == d)
    });
    for p in &positions {
        let short = p.is_short();
        let dir = if short { "SHORT" } else { "LONG" };
        let i = match rows
            .iter()
            .position(|(s, d, _, _, _)| s == &p.symbol && d == dir)
        {
            Some(i) => i,
            None => {
                rows.push((
                    p.symbol.clone(),
                    dir.to_string(),
                    0,
                    p.entry_price,
                    p.entry_price,
                ));
                rows.len() - 1
            }
        };
        let (adds, reference) = (rows[i].2, rows[i].3);
        let mark = p.mark_price;
        let best = if short {
            rows[i].4.min(mark)
        } else {
            rows[i].4.max(mark)
        };
        rows[i].4 = best;
        let pct = |a: f64, b: f64| if short { 1.0 - a / b } else { a / b - 1.0 } * 100.0;
        // How far the best price has gone past the reference, and how far the
        // mark has come back from that best price.
        let went = pct(best, reference);
        let back = -pct(mark, best);
        let due = if rule.retrace_pct > 0.0 {
            went >= rule.step_pct && back >= rule.retrace_pct && pct(mark, reference) > 0.0
        } else {
            pct(mark, reference) >= rule.step_pct
        };
        if adds >= rule.max_adds || !due || mark <= 0.0 {
            continue;
        }
        // Whatever happens next, this step is used: no retry every cycle.
        // With retracement the next step is measured from this swing's extreme.
        rows[i].2 = adds + 1;
        rows[i].3 = if rule.retrace_pct > 0.0 { best } else { mark };
        rows[i].4 = mark;
        save_pyramid_state(&file, &rows);
        let equity = ex.account().await?.equity;
        let qty = p.amount.abs();
        let add = rule.share
            * max_add(
                short,
                qty,
                p.entry_price,
                p.mark_price,
                equity,
                rule.liq_pct,
            );
        let filters = ex.filters(&p.symbol).await?;
        let dq = filters.round_quantity(add / p.mark_price);
        if dq <= 0.0 || filters.check_order(dq, p.mark_price).is_err() {
            info!("{}: no room to add ({add:.0} USDC)", p.symbol);
            continue;
        }
        let side = if short { Side::Sell } else { Side::Buy };
        let fill = ex.market_order(&p.symbol, side, dq, false).await?;
        let price = if fill.average_price > 0.0 {
            fill.average_price
        } else {
            p.mark_price
        };
        let total = qty + dq;
        let avg = (qty * p.entry_price + dq * price) / total;
        // The stop keeps `WATCH_KEEP_PCT` of the gain already made before this
        // add (half by default), so adding never puts that gain at risk in full.
        let before = qty * (p.entry_price - p.mark_price).abs();
        let keep_share = StopGuard::from_env().keep_share;
        let keep = if keep_share > 0.0 { keep_share } else { 0.5 };
        let locked = keep * before / total;
        let wanted = if short { avg - locked } else { avg + locked };
        let stop_level = if (short && wanted > p.mark_price) || (!short && wanted < p.mark_price) {
            wanted
        } else {
            avg
        };
        let grown = FuturesPosition {
            amount: if short { -total } else { total },
            entry_price: avg,
            mark_price: p.mark_price,
            ..p.clone()
        };
        let coin = p.symbol.trim_end_matches("USDC");
        notifier
            .send(&format!(
                "\u{2795} *{coin}* påfyll {}/{}\n+{:.0} USDC {dir} på {}\nPosisjon: {:.0} USDC\nSnitt: {}\nSL: {} (sikrer ca. {:+.0})",
                adds + 1,
                rule.max_adds,
                dq * price,
                fmt_num(price),
                total * p.mark_price,
                fmt_num(avg),
                fmt_num(stop_level),
                total * (stop_level - avg).abs()
            ))
            .await;
        move_stop(
            ex,
            &filters,
            &grown,
            stop_level,
            0.0,
            StopMove::Keep,
            notifier,
            &RETRY_DELAYS,
        )
        .await?;
    }
    save_pyramid_state(&file, &rows);
    Ok(())
}

type Book = (Vec<FuturesPosition>, Vec<(String, Vec<TriggerOrder>)>);

async fn write_book<E: FuturesExchange>(ex: &E, config: &Config) -> Result<Book, String> {
    let account = ex.account().await?;
    let positions: Vec<FuturesPosition> = ex
        .positions()
        .await?
        .into_iter()
        .filter(|p| p.amount != 0.0)
        .collect();
    let mut symbols: BTreeSet<String> = config.trading_pairs.iter().cloned().collect();
    symbols.extend(positions.iter().map(|p| p.symbol.clone()));
    let mut orders = Vec::new();
    for symbol in &symbols {
        orders.push((symbol.clone(), ex.trigger_orders(symbol).await?));
    }
    let text = book_text(now_ms(), account, &positions, &orders);
    let path = crate::risk::state_dir_from_env().join("book.md");
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((positions, orders))
}

/// What the owner was last told about each open position, so status
/// messages go out on events (opened, closed, SL or TP changed, a 1 % move,
/// near SL or liquidation) and once per `WATCH_STATUS_MIN`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    short: bool,
    mark: f64,
    pnl: f64,
    stop: Option<f64>,
    target: Option<f64>,
}

struct StatusClock {
    hourly: u64,
    seen: std::collections::BTreeMap<String, Seen>,
    warned: Vec<(String, u64)>,
    started: bool,
}

static STATUS: Mutex<StatusClock> = Mutex::new(StatusClock {
    hourly: 0,
    seen: std::collections::BTreeMap::new(),
    warned: Vec::new(),
    started: false,
});

/// A move this large (percent of price) since the last message is news.
const MOVE_EVENT_PCT: f64 = 1.0;

/// The tightest stop and the nearest target on the closing side.
fn stop_and_target(p: &FuturesPosition, orders: &[TriggerOrder]) -> (Option<f64>, Option<f64>) {
    let short = p.is_short();
    let closing = if short { Side::Buy } else { Side::Sell };
    let pick = |kind: TriggerKind, low: bool| {
        orders
            .iter()
            .filter(|o| o.kind == Some(kind) && o.side == closing)
            .map(|o| o.trigger_price)
            .reduce(|a, b| if low { a.min(b) } else { a.max(b) })
    };
    (
        pick(TriggerKind::Stop, short),
        pick(TriggerKind::TakeProfit, !short),
    )
}

const HOUR_MS: u64 = 3_600_000;

/// `WATCH_STATUS_MIN` (owner, 2026-12-07: he checks often): minutes between
/// status messages while a position is open; one hour when unset. The bot
/// polls every five minutes, so that is the shortest that means anything.
fn status_every_ms() -> u64 {
    std::env::var("WATCH_STATUS_MIN")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|m| *m > 0)
        .map_or(HOUR_MS, |m| m * 60_000)
}

fn fmt_num(x: f64) -> String {
    if x.abs() >= 100.0 {
        format!("{x:.0}")
    } else if x.abs() >= 1.0 {
        format!("{x:.2}")
    } else {
        format!("{x:.4}")
    }
}

/// One position as two short lines: size, entry, mark and P&L; then the
/// stop, target and liquidation with how far each is from the mark.
#[cfg(test)]
fn status_lines(p: &FuturesPosition, orders: &[TriggerOrder]) -> (String, bool) {
    status_lines_for(p, orders, true)
}

/// `status_lines`; `stop_near` says whether being within 1 % of the stop is
/// a danger (the owner's positions) or by design (the bot's own, whose stop
/// follows the mark closely after an add).
fn status_lines_for(
    p: &FuturesPosition,
    orders: &[TriggerOrder],
    stop_near: bool,
) -> (String, bool) {
    let short = p.is_short();
    let closing = if short { Side::Buy } else { Side::Sell };
    let qty = p.amount.abs();
    let stops: Vec<&TriggerOrder> = orders
        .iter()
        .filter(|o| o.kind == Some(TriggerKind::Stop) && o.side == closing)
        .collect();
    let stop =
        stops
            .iter()
            .map(|o| o.trigger_price)
            .reduce(|a, b| if short { a.min(b) } else { a.max(b) });
    let covered: f64 = stops
        .iter()
        .map(|o| if o.quantity > 0.0 { o.quantity } else { qty })
        .sum::<f64>()
        .min(qty);
    let target = orders
        .iter()
        .filter(|o| o.kind == Some(TriggerKind::TakeProfit) && o.side == closing)
        .map(|o| o.trigger_price)
        .reduce(|a, b| if short { a.max(b) } else { a.min(b) });
    let mark = p.mark_price;
    let away = |level: f64| (level - mark).abs() / mark * 100.0;
    let pnl = p.amount * (mark - p.entry_price);
    let pct = if short {
        p.entry_price / mark - 1.0
    } else {
        mark / p.entry_price - 1.0
    } * 100.0;
    let coin = p.symbol.trim_end_matches("USDC");
    let mut danger = stop.is_none();
    let mut lines = vec![
        format!(
            "{} *{coin}* {}",
            if pnl >= 0.0 { "\u{1f7e2}" } else { "\u{1f534}" },
            if short { "SHORT" } else { "LONG" }
        ),
        format!("Størrelse: {:.0} USDC", qty * mark),
        format!("Inn: {}", fmt_num(p.entry_price)),
        format!("Nå: {}", fmt_num(mark)),
        format!("PnL: `{pnl:+.0}` ({pct:+.1} %)"),
    ];
    match stop {
        Some(sl) => {
            danger |= stop_near && away(sl) < 1.0;
            lines.push(format!("SL: {} ({:.1} % unna)", fmt_num(sl), away(sl)));
            if covered + 1e-9 < qty {
                danger = true;
                lines.push(format!(
                    "\u{26a0}\u{fe0f} SL dekker bare {:.0} % av posisjonen",
                    covered / qty * 100.0
                ));
            }
        }
        None => lines.push("\u{26a0}\u{fe0f} SL: ingen".to_string()),
    }
    lines.push(target.map_or("TP: \u{2013}".to_string(), |t| {
        format!("TP: {} ({:.1} % unna)", fmt_num(t), away(t))
    }));
    if p.liquidation_price > 0.0 {
        danger |= away(p.liquidation_price) < 2.0;
        lines.push(format!(
            "Likvidasjon: {} ({:.1} % unna)",
            fmt_num(p.liquidation_price),
            away(p.liquidation_price)
        ));
    }
    (lines.join("\n"), danger)
}

/// The Telegram messages due this cycle in watch mode.
fn status_updates(
    now: u64,
    positions: &[FuturesPosition],
    orders: &[(String, Vec<TriggerOrder>)],
    quiet: &BTreeSet<String>,
) -> Vec<String> {
    let mut clock = STATUS.lock().unwrap_or_else(|e| e.into_inner());
    status_with(&mut clock, now, positions, orders, quiet)
}

/// `status_updates` on a given clock. Pairs in `quiet` (the bot's own, whose
/// stop it trails often and whose entries and signal exits it announces
/// itself) get no SL, TP, new or closed message; the status, big moves and
/// the danger warning stay. A stop-out clears the record before this runs,
/// so that close is still announced.
fn status_with(
    clock: &mut StatusClock,
    now: u64,
    positions: &[FuturesPosition],
    orders: &[(String, Vec<TriggerOrder>)],
    quiet: &BTreeSet<String>,
) -> Vec<String> {
    let none = Vec::new();
    let mut out = Vec::new();
    let mut lines = Vec::new();
    let mut now_seen = std::collections::BTreeMap::new();
    for p in positions {
        let list = orders
            .iter()
            .find(|(s, _)| s == &p.symbol)
            .map_or(&none, |(_, l)| l);
        let (text, danger) = status_lines_for(p, list, !quiet.contains(&p.symbol));
        let (stop, target) = stop_and_target(p, list);
        let mark = p.mark_price;
        let seen = Seen {
            short: p.is_short(),
            mark,
            pnl: p.amount * (mark - p.entry_price),
            stop,
            target,
        };
        let coin = p.symbol.trim_end_matches("USDC");
        let away = |l: f64| (l - mark).abs() / mark * 100.0;
        let level = |l: Option<f64>| l.map_or("\u{2013}".to_string(), fmt_num);
        match clock.seen.get(&p.symbol).copied().filter(|_| clock.started) {
            // The bot announces its own entries.
            None if clock.started => {
                if !quiet.contains(&p.symbol) {
                    out.push(format!("\u{1f195} Ny posisjon\n{text}"));
                }
            }
            None => {}
            Some(old) => {
                let hush = quiet.contains(&p.symbol);
                if old.stop != stop && !hush {
                    let what = if old.stop.is_none() {
                        "lagt inn"
                    } else {
                        "flyttet"
                    };
                    out.push(match stop {
                        Some(sl) => format!(
                            "\u{1f527} *{coin}* SL {what}\n{} \u{2192} {} ({:.1} % unna)",
                            level(old.stop),
                            fmt_num(sl),
                            away(sl)
                        ),
                        None => format!("\u{26a0}\u{fe0f} *{coin}* SL fjernet"),
                    });
                }
                if old.target != target && !hush {
                    out.push(match target {
                        Some(tp) => format!(
                            "\u{1f3af} *{coin}* TP {}\n{} \u{2192} {} ({:.1} % unna)",
                            if old.target.is_none() {
                                "lagt inn"
                            } else {
                                "flyttet"
                            },
                            level(old.target),
                            fmt_num(tp),
                            away(tp)
                        ),
                        None => format!("\u{1f3af} *{coin}* TP fjernet"),
                    });
                }
                let moved = (mark / old.mark - 1.0) * 100.0;
                if moved.abs() >= MOVE_EVENT_PCT {
                    let ours = (moved < 0.0) == seen.short;
                    out.push(format!(
                        "{} *{coin}* {:.1} % {}\nNå: {}\nPnL: `{:+.0}`",
                        if ours { "\u{1f4c8}" } else { "\u{1f4c9}" },
                        moved.abs(),
                        if ours { "i din favør" } else { "mot deg" },
                        fmt_num(mark),
                        seen.pnl
                    ));
                } else {
                    // Keep the reference price until a full step is made.
                    now_seen.insert(
                        p.symbol.clone(),
                        Seen {
                            mark: old.mark,
                            ..seen
                        },
                    );
                }
            }
        }
        now_seen.entry(p.symbol.clone()).or_insert(seen);
        lines.push((p.symbol.clone(), text, danger));
    }
    if clock.started {
        for (sym, old) in clock
            .seen
            .iter()
            .filter(|(s, _)| !now_seen.contains_key(*s) && !quiet.contains(*s))
        {
            out.push(format!(
                "{} *{}* {} lukket\nResultat: ca. `{:+.0}` (siste pris før lukking)",
                if old.pnl >= 0.0 {
                    "\u{2705}"
                } else {
                    "\u{274c}"
                },
                sym.trim_end_matches("USDC"),
                if old.short { "SHORT" } else { "LONG" },
                old.pnl
            ));
        }
    }
    clock
        .warned
        .retain(|(_, t)| now.saturating_sub(*t) < HOUR_MS / 2);
    for (sym, text, danger) in &lines {
        if *danger && !clock.warned.iter().any(|(s, _)| s == sym) {
            out.push(format!("\u{26a0}\u{fe0f} Nær SL eller likvidasjon\n{text}"));
            clock.warned.push((sym.clone(), now));
        }
    }
    if !lines.is_empty()
        && (now.saturating_sub(clock.hourly) >= status_every_ms() || !clock.started)
    {
        let all: Vec<&str> = lines.iter().map(|(_, t, _)| t.as_str()).collect();
        out.push(all.join("\n\n"));
        clock.hourly = now;
    }
    clock.seen = now_seen;
    clock.started = true;
    out
}

fn book_text(
    now: u64,
    account: FuturesAccount,
    positions: &[FuturesPosition],
    orders: &[(String, Vec<TriggerOrder>)],
) -> String {
    let mut out = format!(
        "Read at {} UTC\nEquity {:.2} (available {:.2})\n",
        {
            let (y, m, d) = crate::archive::civil(now / 86_400_000);
            let mins = now / 60_000 % 1_440;
            format!("{y}-{m:02}-{d:02} {:02}:{:02}", mins / 60, mins % 60)
        },
        account.equity,
        account.available
    );
    if positions.is_empty() {
        out.push_str("No open positions\n");
    }
    for p in positions {
        let side = if p.is_short() { "SHORT" } else { "LONG" };
        let qty = p.amount.abs();
        out.push_str(&format!(
            "{} {side} {:.4} (notional {:.0}) entry {:.2} mark {:.2} liq {:.2} pnl {:+.2}\n",
            p.symbol,
            qty,
            qty * p.mark_price,
            p.entry_price,
            p.mark_price,
            p.liquidation_price,
            p.amount * (p.mark_price - p.entry_price)
        ));
        let mut protected = 0.0;
        for (sym, list) in orders {
            if sym != &p.symbol {
                continue;
            }
            for o in list {
                let what = match o.kind {
                    Some(TriggerKind::Stop) => "stop",
                    Some(TriggerKind::TakeProfit) => "take profit",
                    None => "other trigger",
                };
                let size = if o.quantity > 0.0 {
                    format!("{:.4}", o.quantity)
                } else {
                    "whole position".to_string()
                };
                out.push_str(&format!(
                    "  {what} {:?} at {:.2}, {size}\n",
                    o.side, o.trigger_price
                ));
                let closes = (o.side == Side::Buy) == p.is_short();
                if o.kind == Some(TriggerKind::Stop) && closes {
                    protected += if o.quantity > 0.0 { o.quantity } else { qty };
                }
            }
        }
        if protected + 1e-9 < qty {
            out.push_str(&format!(
                "  WARNING: stops cover {protected:.4} of {qty:.4}\n"
            ));
        }
    }
    for (sym, list) in orders {
        if !list.is_empty() && !positions.iter().any(|p| &p.symbol == sym) {
            out.push_str(&format!(
                "{sym}: {} trigger order(s) without a position\n",
                list.len()
            ));
        }
    }
    out
}

fn entries_paused() -> bool {
    std::env::var("PAUSE_ENTRIES")
        .map(|v| v.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Round `price` to the tick, up when `up` (a short's stop, a long's target:
/// never closer to the market than asked) and down otherwise.
fn round_away(filters: &SymbolFilters, price: f64, up: bool) -> f64 {
    let down = filters.round_price(price);
    if up && down < price && filters.tick_size > 0.0 {
        filters.round_price(down + filters.tick_size * 1.5)
    } else {
        down
    }
}

/// Transfers into and out of the futures wallet today are cash flows, not
/// P&L. Dollar-pegged margin assets count at face value; anything else is
/// left out with a warning.
async fn record_transfers<E: FuturesExchange>(
    ex: &E,
    risk: &mut RiskManager,
) -> Result<(), String> {
    let transfers = ex.transfers(risk.day_open_at_ms()).await?;
    let flows: Vec<CashFlow> = transfers
        .into_iter()
        .filter_map(|t| {
            if DOLLAR_ASSETS.contains(&t.asset.as_str()) {
                Some(CashFlow {
                    id: t.id,
                    time_ms: t.time_ms,
                    value: t.amount,
                })
            } else {
                // Said once per transfer, not once per cycle.
                let first = WARNED_TRANSFERS
                    .lock()
                    .map_or(true, |mut seen| seen.insert(t.id.clone()));
                if first {
                    warn!(
                        "Transfer of {} {} not counted as a cash flow",
                        t.amount, t.asset
                    );
                }
                None
            }
        })
        .collect();
    risk.set_cash_flows(&flows);
    Ok(())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange::{FuturesAccount, OrderOutcome, Transfer, TriggerOrder};

    /// Tests that set environment variables take turns.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[derive(Default)]
    struct Fake {
        positions: Mutex<Vec<FuturesPosition>>,
        triggers: Mutex<Vec<TriggerOrder>>,
        /// Every call, in order.
        log: Mutex<Vec<String>>,
        fill_price: f64,
        stop_rejects: bool,
        /// Stop attempts rejected before one goes through.
        stop_failures: Mutex<u32>,
        /// A stop at exactly this price is always refused.
        reject_stop_at: Option<f64>,
        /// When set, every target is refused with this error.
        target_error: Option<String>,
        /// When set, every klines request fails with this error.
        klines_error: Option<String>,
        hedge: bool,
        /// Collateral held in the futures wallet, as `asset_wallet` reports.
        held: f64,
        /// Regular open orders on the account, besides the conditional ones.
        other_orders: usize,
        /// What `account` reports after a transfer, when set.
        account_after: Mutex<Option<FuturesAccount>>,
        /// When set, every klines request returns these candles.
        candles: Option<Vec<Candle>>,
        /// Which pair each resting order belongs to (order id to symbol).
        /// While empty, every order is returned for every pair; once it has
        /// entries, `trigger_orders` returns only the pair's own and new
        /// orders are filed under the pair they were placed on.
        symbol_of: Mutex<std::collections::BTreeMap<u64, String>>,
        /// A file to read when a market order arrives; what it held is logged.
        probe: Option<PathBuf>,
        /// A reduce-only market order closes the positions, as on the venue.
        closes_on_reduce: bool,
        /// Every cancel of a single order is refused.
        cancel_fails: bool,
        /// A market order that opens or adds changes the position, as on the venue.
        grows: bool,
        /// Every market order that is not reduce-only fails with this error.
        market_error: Option<String>,
        /// When above zero, the price the next market orders fill at.
        next_fill: Mutex<f64>,
        /// The failing market order has filled all the same, as after a timeout.
        fills_anyway: bool,
        /// Every positions read fails.
        positions_error: bool,
        /// This stop price is refused this many times (all the retries of one
        /// attempt), then accepted.
        reject_stop_once: Mutex<(f64, u32)>,
        /// When above zero, market orders fill only this share of the quantity.
        fill_share: f64,
        /// The close of the forming 1m candle, when it is not the snapshot's
        /// price (the last close of the served candles).
        live_price: Option<f64>,
        /// Every 1m klines request fails with this error.
        live_error: Option<String>,
        /// Every 1m klines request returns no candle.
        live_empty: bool,
        /// How long ago the served 1m candle opened (default 30 s).
        live_age_ms: Option<u64>,
        /// Best bid and ask served by `book_ticker` (default: a tight book).
        book: Option<(f64, f64)>,
        /// Every book_ticker request fails with this error.
        book_error: Option<String>,
    }

    impl Fake {
        fn log(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }
        fn push(&self, entry: String) {
            self.log.lock().unwrap().push(entry);
        }
        fn fill_price_cell(&self) -> std::sync::MutexGuard<'_, f64> {
            self.next_fill.lock().unwrap()
        }
        fn fills_at(&self) -> f64 {
            let next = *self.next_fill.lock().unwrap();
            if next > 0.0 {
                next
            } else {
                self.fill_price
            }
        }
    }

    impl FuturesExchange for Fake {
        async fn book_ticker(&self, symbol: &str) -> Result<(f64, f64), String> {
            self.push(format!("book {symbol}"));
            if let Some(e) = &self.book_error {
                return Err(e.clone());
            }
            Ok(self.book.unwrap_or((1_499.95, 1_500.05)))
        }
        async fn klines(
            &self,
            symbol: &str,
            interval: &str,
            _: u32,
        ) -> Result<Vec<Candle>, String> {
            if interval == "1m" {
                self.push(format!("klines1m {symbol}"));
                if let Some(e) = &self.live_error {
                    return Err(e.clone());
                }
                if self.live_empty {
                    return Ok(Vec::new());
                }
                let price = self.live_price.unwrap_or_else(|| {
                    self.candles
                        .as_ref()
                        .and_then(|c| c.last())
                        .map_or(2_000.0, |c| c.close)
                });
                let open_time = now_ms().saturating_sub(self.live_age_ms.unwrap_or(30_000));
                return Ok(vec![Candle {
                    open_time,
                    open: price,
                    high: price,
                    low: price,
                    close: price,
                    volume: 1.0,
                    close_time: open_time + 59_999,
                }]);
            }
            self.push(format!("klines {symbol}"));
            if let Some(e) = &self.klines_error {
                return Err(e.clone());
            }
            if let Some(candles) = &self.candles {
                return Ok(candles.clone());
            }
            Ok(vec![Candle {
                open_time: 0,
                open: 2_000.0,
                high: 2_000.0,
                low: 2_000.0,
                close: 2_000.0,
                volume: 1.0,
                close_time: 1,
            }])
        }
        async fn filters(&self, symbol: &str) -> Result<SymbolFilters, String> {
            Ok(eth(symbol))
        }
        async fn account(&self) -> Result<FuturesAccount, String> {
            if let Some(after) = *self.account_after.lock().unwrap() {
                return Ok(after);
            }
            Ok(FuturesAccount {
                equity: 100.0,
                available: 100.0,
            })
        }
        async fn positions(&self) -> Result<Vec<FuturesPosition>, String> {
            if self.positions_error {
                return Err("positions unavailable".into());
            }
            Ok(self.positions.lock().unwrap().clone())
        }
        async fn trigger_orders(&self, symbol: &str) -> Result<Vec<TriggerOrder>, String> {
            let owner = self.symbol_of.lock().unwrap();
            let all = self.triggers.lock().unwrap().clone();
            if owner.is_empty() {
                return Ok(all);
            }
            Ok(all
                .into_iter()
                .filter(|o| owner.get(&o.id).is_some_and(|s| s == symbol))
                .collect())
        }
        async fn market_order(
            &self,
            symbol: &str,
            side: Side,
            quantity: f64,
            reduce_only: bool,
        ) -> Result<OrderOutcome, String> {
            if let Some(path) = &self.probe {
                self.push(format!("record {:?}", std::fs::read_to_string(path).ok()));
            }
            if reduce_only && self.closes_on_reduce {
                self.positions.lock().unwrap().clear();
            }
            self.push(format!(
                "market {} {quantity}{}",
                side.as_str(),
                if reduce_only { " reduce" } else { "" }
            ));
            if !reduce_only && !self.fills_anyway {
                if let Some(e) = &self.market_error {
                    return Err(e.clone());
                }
            }
            let fill = self.fills_at();
            let quantity = if self.fill_share > 0.0 && !reduce_only {
                quantity * self.fill_share
            } else {
                quantity
            };
            if self.grows && !reduce_only {
                let signed = if side == Side::Buy {
                    quantity
                } else {
                    -quantity
                };
                let mut held = self.positions.lock().unwrap();
                match held.iter_mut().find(|p| p.symbol == symbol) {
                    Some(p) => {
                        let old = p.amount.abs();
                        p.entry_price = (old * p.entry_price + quantity * fill) / (old + quantity);
                        p.amount += signed;
                    }
                    None => held.push(FuturesPosition {
                        symbol: symbol.into(),
                        amount: signed,
                        entry_price: fill,
                        mark_price: fill,
                        liquidation_price: 0.0,
                    }),
                }
            }
            if !reduce_only && self.fills_anyway {
                if let Some(e) = &self.market_error {
                    return Err(e.clone());
                }
            }
            Ok(OrderOutcome {
                symbol: symbol.into(),
                side,
                filled_quantity: quantity,
                average_price: self.fills_at(),
                fills: Vec::new(),
            })
        }
        async fn place_trigger(
            &self,
            symbol: &str,
            side: Side,
            kind: TriggerKind,
            price: f64,
        ) -> Result<u64, String> {
            self.push(format!("trigger {kind:?} {} {price}", side.as_str()));
            if self.stop_rejects && kind == TriggerKind::Stop {
                return Err("rejected".into());
            }
            if kind == TriggerKind::Stop {
                if self.reject_stop_at == Some(price) {
                    return Err("rejected".into());
                }
                {
                    let mut once = self.reject_stop_once.lock().unwrap();
                    if (once.0 - price).abs() < 1e-6 && once.1 > 0 {
                        once.1 -= 1;
                        return Err("rejected for now".into());
                    }
                }
                let mut left = self.stop_failures.lock().unwrap();
                if *left > 0 {
                    *left -= 1;
                    return Err("Binance API error -1003: Too many requests".into());
                }
            }
            if kind == TriggerKind::TakeProfit {
                if let Some(e) = &self.target_error {
                    return Err(e.clone());
                }
            }
            // The order now rests on the venue, as a later read will show.
            let mut triggers = self.triggers.lock().unwrap();
            let id = 100 + triggers.len() as u64;
            let mut owner = self.symbol_of.lock().unwrap();
            if !owner.is_empty() {
                owner.insert(id, symbol.to_string());
            }
            triggers.push(TriggerOrder {
                id,
                kind: Some(kind),
                side,
                trigger_price: price,
                quantity: 0.0,
            });
            Ok(id)
        }
        async fn cancel_trigger(&self, _: &str, id: u64) -> Result<(), String> {
            self.push(format!("cancel {id}"));
            if self.cancel_fails {
                return Err("cancel refused".into());
            }
            self.triggers.lock().unwrap().retain(|o| o.id != id);
            Ok(())
        }
        async fn cancel_all(&self, _: &str) -> Result<(), String> {
            self.push("cancel_all".into());
            Ok(())
        }
        async fn set_leverage(&self, symbol: &str, leverage: u32) -> Result<(), String> {
            self.push(format!("leverage {symbol} {leverage}"));
            Ok(())
        }
        async fn hedge_mode(&self) -> Result<bool, String> {
            Ok(self.hedge)
        }
        async fn transfers(&self, _: u64) -> Result<Vec<Transfer>, String> {
            Ok(Vec::new())
        }
        async fn open_order_count(&self) -> Result<usize, String> {
            Ok(self.triggers.lock().unwrap().len() + self.other_orders)
        }
        async fn asset_wallet(&self, _: &str) -> Result<f64, String> {
            Ok(self.held)
        }
    }

    /// ETHUSDC perpetual rules: 0.001 lot, 0.01 tick, 20 minimum.
    fn eth(symbol: &str) -> SymbolFilters {
        SymbolFilters {
            symbol: symbol.into(),
            base_asset: "ETH".into(),
            quote_asset: "USDC".into(),
            step_size: 0.001,
            min_qty: 0.001,
            max_qty: 10_000.0,
            tick_size: 0.01,
            min_notional: 20.0,
        }
    }

    fn position(amount: f64) -> FuturesPosition {
        FuturesPosition {
            symbol: "ETHUSDC".into(),
            amount,
            entry_price: 2_000.0,
            mark_price: 2_000.0,
            liquidation_price: 0.0,
        }
    }

    #[test]
    fn book_warns_when_a_stop_covers_only_part_of_a_position() {
        let pos = FuturesPosition {
            symbol: "BTCUSDC".into(),
            amount: -0.25,
            entry_price: 47_800.0,
            mark_price: 47_700.0,
            liquidation_price: 49_930.0,
        };
        let half = TriggerOrder {
            id: 1,
            kind: Some(TriggerKind::Stop),
            side: Side::Buy,
            trigger_price: 49_400.0,
            quantity: 0.12,
        };
        let acct = FuturesAccount {
            equity: 619.0,
            available: 300.0,
        };
        let text = book_text(
            1_765_000_000_000,
            acct,
            std::slice::from_ref(&pos),
            &[("BTCUSDC".into(), vec![half.clone()])],
        );
        assert!(text.contains("BTCUSDC SHORT 0.2500") && text.contains("pnl +25.00"));
        assert!(text.contains("stop Buy at 49400.00, 0.1200") && text.contains("WARNING"));
        let whole = TriggerOrder {
            quantity: 0.0,
            ..half
        };
        let text = book_text(
            1_765_000_000_000,
            acct,
            &[pos],
            &[("BTCUSDC".into(), vec![whole])],
        );
        assert!(text.contains("whole position") && !text.contains("WARNING"));
    }

    #[test]
    fn watch_alert_counts_the_positions_already_open() {
        std::env::set_var("WATCH_MARGIN", "150");
        std::env::set_var("WATCH_LEVERAGE", "35");
        let open = [OpenNote {
            symbol: "BTCUSDC".into(),
            side: "SHORT",
            notional: 11_888.0,
            stop: Some(49_400.0),
            liquidation: 49_930.7,
        }];
        let msg = watch_alert(
            "ETHUSDC",
            true,
            1_480.0,
            1_700.0,
            Some(41.0),
            25.0,
            619.0,
            0.6,
            50,
            &open,
        );
        println!("{msg}");
        assert!(msg.contains("Åpent: BTC SHORT 11888 \u{b7} SL 49400 \u{b7} likv 49931"));
        // 5250 new plus 11888 open on 619: 80 % of a 3.1 % cushion.
        assert!(msg.contains("SL `1516.84`") && msg.contains("tap `131`"));
        assert_eq!(msg.lines().count(), 4);
        std::env::remove_var("WATCH_MARGIN");
        std::env::remove_var("WATCH_LEVERAGE");
    }

    #[test]
    fn max_add_matches_the_worked_example() {
        // His BTC short at the first step (5 % down): about 10 700 USDC.
        let a = max_add(true, 0.249, 47_798.55, 45_409.0, 1_211.0, 5.0);
        assert!((10_500.0..=10_800.0).contains(&a), "{a}");
        // No equity to spare: nothing.
        assert_eq!(max_add(true, 0.249, 47_798.55, 45_409.0, 300.0, 5.0), 0.0);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn pyramid_adds_once_per_step_and_moves_the_stop_to_the_average() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("pyr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(PYRAMID_FILE);
        let _ = std::fs::remove_file(&file);
        let ex = Fake::default();
        ex.positions.lock().unwrap().push(FuturesPosition {
            symbol: "ETHUSDC".into(),
            amount: -0.1,
            entry_price: 2_000.0,
            mark_price: 1_880.0,
            liquidation_price: 3_000.0,
        });
        ex.triggers.lock().unwrap().push(TriggerOrder {
            id: 9,
            kind: Some(TriggerKind::Stop),
            side: Side::Buy,
            trigger_price: 2_100.0,
            quantity: 0.1,
        });
        *ex.account_after.lock().unwrap() = Some(FuturesAccount {
            equity: 120.0,
            available: 100.0,
        });
        std::env::set_var("STATE_DIR", &dir);
        std::env::set_var("WATCH_PYRAMID_STEP_PCT", "5");
        std::env::set_var("WATCH_PYRAMID_MAX", "3");
        pyramid(&ex, &quiet(), &BTreeSet::new()).await.unwrap();
        // Same price again: the step is used, no second add.
        pyramid(&ex, &quiet(), &BTreeSet::new()).await.unwrap();
        std::env::remove_var("WATCH_PYRAMID_STEP_PCT");
        std::env::remove_var("WATCH_PYRAMID_MAX");
        std::env::remove_var("STATE_DIR");
        let sells = ex
            .log()
            .iter()
            .filter(|c| c.starts_with("market SELL"))
            .count();
        assert_eq!(sells, 1, "{:?}", ex.log());
        let stops = ex.triggers.lock().unwrap().clone();
        assert_eq!(stops.len(), 1);
        // Half of the 12 already made is kept: the stop sits below the average.
        assert!(
            stops[0].trigger_price > 1_880.0 && stops[0].trigger_price < 1_960.0,
            "{stops:?}"
        );
        assert!(std::fs::read_to_string(&file)
            .unwrap()
            .starts_with("ETHUSDC SHORT 1 1880"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn pyramid_with_retrace_waits_for_the_bounce() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("pyr-rt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::fs::remove_file(dir.join(PYRAMID_FILE));
        let ex = Fake::default();
        let at = |mark: f64| FuturesPosition {
            symbol: "ETHUSDC".into(),
            amount: -0.1,
            entry_price: 2_000.0,
            mark_price: mark,
            liquidation_price: 3_000.0,
        };
        ex.triggers.lock().unwrap().push(TriggerOrder {
            id: 9,
            kind: Some(TriggerKind::Stop),
            side: Side::Buy,
            trigger_price: 2_100.0,
            quantity: 0.0,
        });
        *ex.account_after.lock().unwrap() = Some(FuturesAccount {
            equity: 120.0,
            available: 100.0,
        });
        std::env::set_var("STATE_DIR", &dir);
        std::env::set_var("WATCH_PYRAMID_STEP_PCT", "4");
        std::env::set_var("WATCH_PYRAMID_MAX", "3");
        std::env::set_var("WATCH_PYRAMID_RETRACE_PCT", "1.5");
        let sells = |ex: &Fake| {
            ex.log()
                .iter()
                .filter(|c| c.starts_with("market SELL"))
                .count()
        };
        // 5 % down: the step is made, but no bounce yet.
        *ex.positions.lock().unwrap() = vec![at(1_900.0)];
        pyramid(&ex, &quiet(), &BTreeSet::new()).await.unwrap();
        assert_eq!(sells(&ex), 0);
        // Lower still, then a 2 % bounce off 1880: add into it.
        *ex.positions.lock().unwrap() = vec![at(1_880.0)];
        pyramid(&ex, &quiet(), &BTreeSet::new()).await.unwrap();
        assert_eq!(sells(&ex), 0);
        *ex.positions.lock().unwrap() = vec![at(1_918.0)];
        pyramid(&ex, &quiet(), &BTreeSet::new()).await.unwrap();
        std::env::remove_var("WATCH_PYRAMID_STEP_PCT");
        std::env::remove_var("WATCH_PYRAMID_MAX");
        std::env::remove_var("WATCH_PYRAMID_RETRACE_PCT");
        std::env::remove_var("STATE_DIR");
        assert_eq!(sells(&ex), 1, "{:?}", ex.log());
        // The next step is measured from the swing low, 1880.
        let state = std::fs::read_to_string(dir.join(PYRAMID_FILE)).unwrap();
        assert!(state.starts_with("ETHUSDC SHORT 1 1880 1918"), "{state}");
    }

    #[test]
    fn stop_guard_goes_to_entry_at_three_and_keeps_half_from_six() {
        let g = StopGuard {
            breakeven_pct: 3.0,
            keep_from_pct: 6.0,
            keep_share: 0.5,
        };
        let mut short = position(-1.0); // entry 2000
        short.mark_price = 1_960.0; // 2 %
        assert_eq!(guard_level(&short, &g), None);
        short.mark_price = 1_930.0; // 3.5 %
        assert_eq!(guard_level(&short, &g), Some(2_000.0));
        short.mark_price = 1_800.0; // 10 %: keep 100 of 200
        assert_eq!(guard_level(&short, &g), Some(1_900.0));
        let mut long = position(1.0);
        long.mark_price = 2_200.0;
        assert_eq!(guard_level(&long, &g), Some(2_100.0));
        long.mark_price = 1_900.0;
        assert_eq!(guard_level(&long, &g), None);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn stop_guard_tightens_his_stop_and_never_opens_or_closes() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ex = Fake::default();
        {
            let mut p = ex.positions.lock().unwrap();
            p.push(FuturesPosition {
                symbol: "ETHUSDC".into(),
                amount: -1.0,
                entry_price: 2_000.0,
                mark_price: 1_800.0,
                liquidation_price: 2_400.0,
            });
        }
        ex.triggers.lock().unwrap().push(TriggerOrder {
            id: 7,
            kind: Some(TriggerKind::Stop),
            side: Side::Buy,
            trigger_price: 2_100.0,
            quantity: 0.5,
        });
        std::env::set_var("WATCH_BE_PCT", "3");
        std::env::set_var("WATCH_KEEP_FROM_PCT", "6");
        std::env::set_var("WATCH_KEEP_PCT", "50");
        guard_stops(&ex, &quiet(), &BTreeSet::new()).await.unwrap();
        std::env::remove_var("WATCH_BE_PCT");
        std::env::remove_var("WATCH_KEEP_FROM_PCT");
        std::env::remove_var("WATCH_KEEP_PCT");
        let stops = ex.triggers.lock().unwrap().clone();
        assert_eq!(stops.len(), 1);
        assert_eq!(stops[0].trigger_price, 1_900.0);
        assert!(!ex.log().iter().any(|c| c.starts_with("market")));
    }

    #[test]
    fn trade_status_is_hourly_with_warnings_and_open_close_notes() {
        // A clock of its own: the shared one is moved by every cycle test.
        let none = BTreeSet::new();
        let mut clock = StatusClock {
            hourly: 0,
            seen: Default::default(),
            warned: Vec::new(),
            started: false,
        };
        let mut status_updates =
            |now: u64,
             p: &[FuturesPosition],
             o: &[(String, Vec<TriggerOrder>)],
             q: &BTreeSet<String>| status_with(&mut clock, now, p, o, q);
        let pos = FuturesPosition {
            symbol: "BTCUSDC".into(),
            amount: -0.2468,
            entry_price: 47_798.5,
            mark_price: 47_372.0,
            liquidation_price: 50_070.5,
        };
        let stop = TriggerOrder {
            id: 1,
            kind: Some(TriggerKind::Stop),
            side: Side::Buy,
            trigger_price: 49_400.0,
            quantity: 0.0,
        };
        let orders = vec![("BTCUSDC".to_string(), vec![stop])];
        let (text, danger) = status_lines(&pos, &orders[0].1);
        println!("{text}");
        assert!(text.contains("*BTC* SHORT\nStørrelse: 11691 USDC") && text.contains("`+105`"));
        assert!(
            text.contains("SL: 49400 (4.3 % unna)")
                && text.contains("Likvidasjon: 50070 (5.7 % unna)")
        );
        let half = TriggerOrder {
            quantity: 0.117,
            ..orders[0].1[0].clone()
        };
        let (partial, warn) = status_lines(&pos, &[half]);
        assert!(warn && partial.contains("dekker bare 47 %"));
        assert!(!danger);

        let t0 = 10 * HOUR_MS;
        // First cycle: the current status once.
        assert_eq!(
            status_updates(t0, std::slice::from_ref(&pos), &orders, &none).len(),
            1
        );
        // Ten minutes later: nothing.
        assert!(
            status_updates(t0 + 600_000, std::slice::from_ref(&pos), &orders, &none).is_empty()
        );
        // Within 1 % of the stop: one warning, not repeated for 30 minutes.
        let near = FuturesPosition {
            mark_price: 49_100.0,
            ..pos.clone()
        };
        let w = status_updates(t0 + 1_200_000, std::slice::from_ref(&near), &orders, &none);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w[0].contains("mot deg") && w[1].contains("Nær SL"));
        assert!(
            status_updates(t0 + 1_500_000, std::slice::from_ref(&near), &orders, &none).is_empty()
        );
        // An hour after the first: the move back and the hourly status.
        let h = status_updates(t0 + HOUR_MS, std::slice::from_ref(&pos), &orders, &none);
        assert!(h.len() == 2 && h[0].contains("i din favør"), "{h:?}");
        // The stop moved by hand.
        let moved = vec![(
            "BTCUSDC".to_string(),
            vec![TriggerOrder {
                trigger_price: 48_000.0,
                ..orders[0].1[0].clone()
            }],
        )];
        let m = status_updates(
            t0 + HOUR_MS + 300_000,
            std::slice::from_ref(&pos),
            &moved,
            &none,
        );
        assert!(
            m.len() == 1 && m[0].contains("SL flyttet\n49400 \u{2192} 48000"),
            "{m:?}"
        );
        // Closed.
        let c = status_updates(t0 + HOUR_MS + 600_000, &[], &orders, &none);
        assert!(
            c.len() == 1 && c[0].contains("lukket") && c[0].contains("+105"),
            "{c:?}"
        );
        // Opened again.
        let o = status_updates(
            t0 + HOUR_MS + 1_200_000,
            std::slice::from_ref(&pos),
            &orders,
            &none,
        );
        assert!(o.len() == 1 && o[0].contains("Ny posisjon"));
    }

    #[test]
    fn watch_mode_alerts_once_per_signal_candle() {
        assert!(first_alert("TESTUSDC", 1));
        assert!(!first_alert("TESTUSDC", 1));
        assert!(first_alert("TESTUSDC", 2));
        let held = watch_alert(
            "BTCUSDC",
            true,
            40_000.0,
            44_000.0,
            Some(20.0),
            25.0,
            300.0,
            0.6,
            50,
            &[],
        );
        assert!(held.contains("SHORT") && held.contains("(10.0 %)") && held.contains("vent"));
        assert!(held.contains("`32000.00`"), "2R target below a short");
        let ok = watch_alert(
            "BTCUSDC",
            false,
            50_000.0,
            47_500.0,
            Some(60.0),
            25.0,
            0.0,
            0.6,
            50,
            &[],
        );
        assert!(ok.contains("LONG") && ok.contains("timing ok"));
    }

    #[test]
    fn keep_profit_keeps_half_of_the_gain_from_fifty_roi() {
        let rule = KeepProfit {
            keep: 0.5,
            from_roi: 50.0,
        };
        let mut short = position(-1.0);
        // 2 % down at 20x is 40 % ROI: not yet.
        short.mark_price = 1_960.0;
        assert_eq!(keep_level(&short, 20.0, &rule), None);
        // 10 % down is 200 % ROI: the stop keeps half, 5 % below entry.
        short.mark_price = 1_800.0;
        assert_eq!(keep_level(&short, 20.0, &rule), Some(1_900.0));
        let mut long = position(1.0);
        long.mark_price = 2_100.0;
        assert_eq!(keep_level(&long, 20.0, &rule), Some(2_050.0));
        long.mark_price = 1_900.0;
        assert_eq!(keep_level(&long, 20.0, &rule), None);
        let off = KeepProfit {
            keep: 0.0,
            from_roi: 50.0,
        };
        assert_eq!(keep_level(&long, 20.0, &off), None);
    }

    /// Three retries, no waiting.
    const NO_WAIT: [Duration; 3] = [Duration::ZERO; 3];

    fn quiet() -> Notifier {
        Notifier::disabled("USDC")
    }

    // ----- sizing -----

    #[test]
    fn size_is_risk_at_the_stop_capped_by_margin() {
        let f = eth("ETHUSDC");
        // 1% of 100 at a 40 stop: 0.025 ETH (50 notional), under the cap.
        let p = plan_entry(false, 2_000.0, 1_960.0, 100.0, 100.0, 0.01, 3, 1, &f).unwrap();
        assert!((p.quantity - 0.025).abs() < 1e-12);
        // 10% risk wants 0.25 ETH (500); 3x on 100 caps at 285 -> 0.142.
        let p = plan_entry(false, 2_000.0, 1_960.0, 100.0, 100.0, 0.10, 3, 1, &f).unwrap();
        assert!((p.quantity - 0.142).abs() < 1e-12);
        // A short sizes the same from above.
        let p = plan_entry(true, 2_000.0, 2_040.0, 100.0, 100.0, 0.01, 3, 1, &f).unwrap();
        assert!((p.quantity - 0.025).abs() < 1e-12);
    }

    #[test]
    fn margin_is_split_over_the_position_slots() {
        let f = eth("ETHUSDC");
        // 75 of equity at 20x, three slots: 25 each, 475 notional.
        let p = plan_entry(true, 2_000.0, 2_080.0, 75.0, 75.0, 0.8, 20, 3, &f).unwrap();
        assert!((p.quantity - 0.237).abs() < 1e-12);
        // With two slots in use, the last one gets what is left, never more.
        let p = plan_entry(true, 2_000.0, 2_080.0, 75.0, 20.0, 0.8, 20, 3, &f).unwrap();
        assert!((p.quantity - 0.19).abs() < 1e-12);
    }

    #[test]
    fn leverage_is_held_between_one_and_fifty() {
        assert_eq!(parse_leverage(None), 3);
        assert_eq!(parse_leverage(Some("5")), 5);
        assert_eq!(parse_leverage(Some(" 20 ")), 20);
        assert_eq!(parse_leverage(Some("50")), 50);
        assert_eq!(parse_leverage(Some("125")), 50);
        assert_eq!(parse_leverage(Some("0")), 1);
        assert_eq!(parse_leverage(Some("lots")), 3);
    }

    #[test]
    fn five_x_lifts_the_margin_cap_but_not_the_risk() {
        let f = eth("ETHUSDC");
        // 10% of 83 at a 2.5% stop wants 0.166 ETH (332 notional).
        // 3x on 83 caps at 236.55 -> 0.118; 5x allows 394 -> the full 0.166.
        let at3 = plan_entry(false, 2_000.0, 1_950.0, 83.0, 83.0, 0.10, 3, 1, &f).unwrap();
        let at5 = plan_entry(false, 2_000.0, 1_950.0, 83.0, 83.0, 0.10, 5, 1, &f).unwrap();
        assert!((at3.quantity - 0.118).abs() < 1e-12);
        assert!((at5.quantity - 0.166).abs() < 1e-12);
        // Same stop distance, so a stop-out at 5x still costs 10% of equity.
        assert!((at5.quantity * 50.0 - 8.3).abs() < 1e-9);
    }

    #[test]
    fn an_order_under_the_venue_minimum_is_skipped_not_rounded_up() {
        // The BTCUSDC case: 23 of equity at 3x cannot reach a 0.001 BTC order.
        let btc = SymbolFilters {
            min_notional: 50.0,
            ..eth("BTCUSDC")
        };
        let err =
            plan_entry(false, 78_000.0, 76_000.0, 23.32, 23.32, 0.10, 3, 1, &btc).unwrap_err();
        assert!(err.contains("smallest order 78.00"), "{err}");
    }

    #[test]
    fn a_stop_on_the_wrong_side_is_refused() {
        let f = eth("ETHUSDC");
        assert!(plan_entry(false, 2_000.0, 2_010.0, 100.0, 100.0, 0.01, 3, 1, &f).is_err());
        assert!(plan_entry(true, 2_000.0, 1_990.0, 100.0, 100.0, 0.01, 3, 1, &f).is_err());
    }

    #[test]
    fn a_stop_beyond_liquidation_is_refused() {
        // 0.142 ETH on 100 of equity liquidates about 700 away, so a stop
        // 1,000 away is never reached.
        let f = eth("ETHUSDC");
        let err = plan_entry(false, 2_000.0, 1_000.0, 100.0, 100.0, 1.0, 3, 1, &f).unwrap_err();
        assert!(err.contains("liquidation"), "{err}");
    }

    #[test]
    fn cross_liquidation_is_where_the_loss_meets_maintenance_margin() {
        // 0.1 ETH at 2000 on 100 equity: maintenance 1.0, cushion 990 per ETH.
        let liq = liquidation_price(2_000.0, 0.1, 100.0, false).unwrap();
        assert!((liq - 1_010.0).abs() < 1e-9);
        let liq = liquidation_price(2_000.0, 0.1, 100.0, true).unwrap();
        assert!((liq - 2_990.0).abs() < 1e-9);
        assert_eq!(liquidation_price(2_000.0, 0.01, 100.0, false), None);
    }

    // ----- execution -----

    #[tokio::test]
    async fn a_long_gets_a_stop_below_and_a_2r_target_above() {
        let ex = Fake {
            fill_price: 2_000.0,
            ..Default::default()
        };
        let plan = EntryPlan { quantity: 0.025 };
        open_position(
            &ex,
            &eth("ETHUSDC"),
            false,
            plan,
            1_960.0,
            true,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert_eq!(
            ex.log(),
            vec![
                "market BUY 0.025",
                "trigger Stop SELL 1960",
                "trigger TakeProfit SELL 2080",
            ]
        );
    }

    #[tokio::test]
    async fn a_short_gets_a_stop_above_and_a_2r_target_below() {
        let ex = Fake {
            fill_price: 2_000.0,
            ..Default::default()
        };
        let plan = EntryPlan { quantity: 0.025 };
        open_position(
            &ex,
            &eth("ETHUSDC"),
            true,
            plan,
            2_040.0,
            true,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert_eq!(
            ex.log(),
            vec![
                "market SELL 0.025",
                "trigger Stop BUY 2040",
                "trigger TakeProfit BUY 1920",
            ]
        );
    }

    #[tokio::test]
    async fn an_entry_that_cannot_get_a_stop_is_closed_again() {
        let ex = Fake {
            fill_price: 2_000.0,
            stop_rejects: true,
            ..Default::default()
        };
        let plan = EntryPlan { quantity: 0.025 };
        let result = open_position(
            &ex,
            &eth("ETHUSDC"),
            false,
            plan,
            1_960.0,
            true,
            &quiet(),
            &NO_WAIT,
        )
        .await;
        assert!(result.is_err());
        assert_eq!(
            ex.log(),
            vec![
                "market BUY 0.025",
                "trigger Stop SELL 1960",
                "trigger Stop SELL 1960",
                "trigger Stop SELL 1960",
                "trigger Stop SELL 1960",
                "market SELL 0.025 reduce",
            ]
        );
    }

    #[tokio::test]
    async fn a_rate_limited_stop_is_retried_until_it_goes_in() {
        let ex = Fake {
            fill_price: 2_000.0,
            stop_failures: Mutex::new(2),
            ..Default::default()
        };
        let plan = EntryPlan { quantity: 0.025 };
        open_position(
            &ex,
            &eth("ETHUSDC"),
            false,
            plan,
            1_960.0,
            true,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert_eq!(
            ex.log(),
            vec![
                "market BUY 0.025",
                "trigger Stop SELL 1960",
                "trigger Stop SELL 1960",
                "trigger Stop SELL 1960",
                "trigger TakeProfit SELL 2080",
            ],
            "kept, not closed: the third attempt went in"
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_rate_limit_ends_the_cycle_instead_of_trying_every_pair() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ex = Fake {
            klines_error: Some("Binance API error -1003: Too many requests".into()),
            ..Default::default()
        };
        let mut config = test_config();
        config.trading_pairs = vec!["ETHUSDC".into(), "SOLUSDC".into(), "BTCUSDC".into()];
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        let err = run_cycle(
            &ex,
            &config,
            3,
            &mut risk,
            &quiet(),
            &StrategyParams::default(),
            no_wallet(),
            &mut Owned::default(),
        )
        .await
        .unwrap_err();
        assert!(is_rate_limited(&err), "{err}");
        assert!(
            ex.log().iter().all(|l| !l.contains("SOLUSDC")),
            "stopped at the first pair: {:?}",
            ex.log()
        );
    }

    #[test]
    fn rate_limits_pause_and_other_errors_do_not() {
        let poll = 900_000;
        let limited = "Binance API error -1003: Too many requests; current limit of IP(1.2.3.4) \
                       is 2400 requests per minute.";
        assert_eq!(rate_limit_wait_ms(limited, 0, poll), Some(poll));
        // A ban waits until it lifts, plus a margin.
        let banned = "Binance API error -1003: Way too many requests; IP(1.2.3.4) banned \
                      until 7200000. Please use the websocket for live updates to avoid bans.";
        let wait = rate_limit_wait_ms(banned, 0, poll).unwrap();
        assert!(wait > 7_200_000 && wait < 7_300_000, "{wait}");
        assert_eq!(
            rate_limit_wait_ms("Binance API error -2019: Margin is insufficient.", 0, poll),
            None
        );
    }

    #[tokio::test]
    async fn a_fill_past_the_stop_is_closed_without_placing_one() {
        let ex = Fake {
            fill_price: 1_955.0,
            ..Default::default()
        };
        let plan = EntryPlan { quantity: 0.025 };
        let result = open_position(
            &ex,
            &eth("ETHUSDC"),
            false,
            plan,
            1_960.0,
            true,
            &quiet(),
            &NO_WAIT,
        )
        .await;
        assert!(result.is_err());
        assert_eq!(
            ex.log(),
            vec!["market BUY 0.025", "market SELL 0.025 reduce"]
        );
    }

    #[tokio::test]
    async fn an_unprotected_position_gets_an_emergency_stop() {
        let ex = Fake::default();
        let f = eth("ETHUSDC");
        ensure_stop(
            &ex,
            &f,
            &position(-0.02),
            Some(40.0),
            1.5,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        ensure_stop(&ex, &f, &position(0.02), None, 1.5, &quiet(), &NO_WAIT)
            .await
            .unwrap();
        assert_eq!(
            ex.log(),
            vec!["trigger Stop BUY 2060", "trigger Stop SELL 1960"]
        );
    }

    #[tokio::test]
    async fn a_protected_position_is_left_alone() {
        let ex = Fake::default();
        ex.triggers.lock().unwrap().push(TriggerOrder {
            id: 7,
            kind: Some(TriggerKind::Stop),
            side: Side::Sell,
            trigger_price: 1_950.0,
            quantity: 0.0,
        });
        ensure_stop(
            &ex,
            &eth("ETHUSDC"),
            &position(0.02),
            Some(40.0),
            1.5,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert!(ex.log().is_empty());
        // A stop on the wrong side does not protect a short.
        ensure_stop(
            &ex,
            &eth("ETHUSDC"),
            &position(-0.02),
            Some(40.0),
            1.5,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert_eq!(ex.log(), vec!["trigger Stop BUY 2060"]);
    }

    fn with_liquidation(mut pos: FuturesPosition, liq: f64) -> FuturesPosition {
        pos.liquidation_price = liq;
        pos
    }

    /// The stop `ensure_stop` placed on a bare exchange, as a price.
    async fn emergency_stop(pos: &FuturesPosition, atr: Option<f64>, stop_atr: f64) -> f64 {
        let ex = Fake::default();
        ensure_stop(&ex, &eth("ETHUSDC"), pos, atr, stop_atr, &quiet(), &NO_WAIT)
            .await
            .unwrap();
        let log = ex.log();
        assert_eq!(log.len(), 1, "{log:?}");
        log[0].rsplit(' ').next().unwrap().parse().unwrap()
    }

    #[tokio::test]
    async fn the_emergency_stop_distance_follows_stop_atr() {
        // Mark 2000, ATR 40.
        for (stop_atr, distance) in [(0.5, 20.0), (1.5, 60.0), (3.0, 120.0)] {
            assert_eq!(
                emergency_stop(&position(-0.02), Some(40.0), stop_atr).await,
                2_000.0 + distance
            );
            assert_eq!(
                emergency_stop(&position(0.02), Some(40.0), stop_atr).await,
                2_000.0 - distance
            );
        }
    }

    #[tokio::test]
    async fn the_emergency_stop_never_lies_beyond_liquidation() {
        // 3 ATR = 120 away, but liquidation is 100 away: 80 % of 100.
        assert_eq!(
            emergency_stop(&with_liquidation(position(-0.02), 2_100.0), Some(40.0), 3.0).await,
            2_080.0
        );
        assert_eq!(
            emergency_stop(&with_liquidation(position(0.02), 1_900.0), Some(40.0), 3.0).await,
            1_920.0
        );
        // The 2 % fallback (40) is capped too: liquidation 30 away.
        assert_eq!(
            emergency_stop(&with_liquidation(position(-0.02), 2_030.0), None, 1.5).await,
            2_024.0
        );
        assert_eq!(
            emergency_stop(&with_liquidation(position(0.02), 1_970.0), None, 1.5).await,
            1_976.0
        );
        // Liquidation farther away than the stop: the stop is unchanged.
        assert_eq!(
            emergency_stop(&with_liquidation(position(-0.02), 2_500.0), Some(40.0), 1.5).await,
            2_060.0
        );
        // No liquidation price, or one on the winning side: unchanged.
        for (amount, liq) in [(-0.02, 0.0), (0.02, 0.0), (-0.02, 1_900.0), (0.02, 2_100.0)] {
            let stop =
                emergency_stop(&with_liquidation(position(amount), liq), Some(40.0), 3.0).await;
            assert_eq!(stop, if amount < 0.0 { 2_120.0 } else { 1_880.0 }, "{liq}");
        }
        // No ATR keeps the 2 % fallback.
        assert_eq!(emergency_stop(&position(-0.02), None, 0.5).await, 2_040.0);
        assert_eq!(emergency_stop(&position(0.02), None, 3.0).await, 1_960.0);
    }

    fn stop_at(id: u64, price: f64) -> TriggerOrder {
        TriggerOrder {
            id,
            kind: Some(TriggerKind::Stop),
            side: Side::Buy,
            trigger_price: price,
            quantity: 0.0,
        }
    }

    #[tokio::test]
    async fn the_trailing_stop_follows_a_falling_short_down() {
        let ex = Fake::default();
        ex.triggers.lock().unwrap().push(stop_at(7, 2_100.0));
        let short = FuturesPosition {
            mark_price: 1_900.0,
            ..position(-0.02)
        };
        // 3 x 20 ATR behind a 1 900 mark: 1 960.
        let level = trailing_level(true, short.mark_price, 20.0, 3.0);
        assert_eq!(level, 1_960.0);
        move_stop(
            &ex,
            &eth("ETHUSDC"),
            &short,
            level,
            2.0,
            StopMove::Trail,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert_eq!(ex.log(), vec!["cancel 7", "trigger Stop BUY 1960"]);
    }

    #[tokio::test]
    async fn the_trailing_stop_never_loosens_and_skips_tiny_steps() {
        let short = FuturesPosition {
            mark_price: 1_900.0,
            ..position(-0.02)
        };
        let f = eth("ETHUSDC");
        // Already tighter than the trailing level: left alone.
        let ex = Fake::default();
        ex.triggers.lock().unwrap().push(stop_at(7, 1_950.0));
        move_stop(
            &ex,
            &f,
            &short,
            1_960.0,
            2.0,
            StopMove::Trail,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert!(ex.log().is_empty());
        // Looser by less than the minimum step: waits.
        let ex = Fake::default();
        ex.triggers.lock().unwrap().push(stop_at(7, 1_961.0));
        move_stop(
            &ex,
            &f,
            &short,
            1_960.0,
            2.0,
            StopMove::Trail,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert!(ex.log().is_empty());
        // A level on the wrong side of the mark would fire at once: refused.
        let ex = Fake::default();
        ex.triggers.lock().unwrap().push(stop_at(7, 2_100.0));
        move_stop(
            &ex,
            &f,
            &short,
            1_890.0,
            2.0,
            StopMove::Trail,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert!(ex.log().is_empty());
        // No stop at all: ensure_stop's job, never a second one here.
        let ex = Fake::default();
        move_stop(
            &ex,
            &f,
            &short,
            1_960.0,
            2.0,
            StopMove::Trail,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert!(ex.log().is_empty());
    }

    #[tokio::test]
    async fn break_even_still_places_a_stop_when_there_is_none() {
        let ex = Fake::default();
        let short = FuturesPosition {
            mark_price: 1_900.0,
            ..position(-0.02)
        };
        move_stop_to_entry(&ex, &eth("ETHUSDC"), &short, &quiet(), &NO_WAIT)
            .await
            .unwrap();
        assert_eq!(ex.log(), vec!["trigger Stop BUY 2000"]);
    }

    #[tokio::test]
    async fn a_long_with_an_unknown_fill_price_still_gets_its_stop() {
        // The order response said 0 and the position did not show yet: the
        // long must keep its planned stop, not be closed as "past the stop".
        let ex = Fake::default();
        let plan = EntryPlan { quantity: 0.025 };
        open_position(
            &ex,
            &eth("ETHUSDC"),
            false,
            plan,
            1_960.0,
            false,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert_eq!(ex.log(), vec!["market BUY 0.025", "trigger Stop SELL 1960"]);
    }

    #[test]
    fn risk_steps_down_as_the_account_grows() {
        let steps = parse_risk_steps("2500:30, 1000:35,oops,5000:25");
        assert_eq!(steps, vec![(1000.0, 0.35), (2500.0, 0.30), (5000.0, 0.25)]);
        assert_eq!(risk_for_equity(200.0, 0.40, &steps), 0.40);
        assert_eq!(risk_for_equity(1000.0, 0.40, &steps), 0.35);
        assert_eq!(risk_for_equity(3000.0, 0.40, &steps), 0.30);
        assert_eq!(risk_for_equity(9000.0, 0.40, &steps), 0.25);
        assert_eq!(risk_for_equity(9000.0, 0.40, &[]), 0.40);
    }

    #[test]
    fn the_1h_timing_holds_back_entries_into_an_extreme_hour() {
        assert!(hour_blocks(true, 20.0, 25.0));
        assert!(!hour_blocks(true, 30.0, 25.0));
        assert!(hour_blocks(false, 80.0, 25.0));
        assert!(!hour_blocks(false, 70.0, 25.0));
    }

    #[test]
    fn the_lock_rule_fires_at_an_rsi_extreme_in_profit_only() {
        let p = StrategyParams {
            lock_rsi: 15.0,
            lock_share: 0.5,
            ..StrategyParams::default()
        };
        let short = FuturesPosition {
            mark_price: 1_900.0,
            ..position(-0.02)
        };
        assert!(lock_due(&short, 10.0, &p));
        assert!(!lock_due(&short, 20.0, &p));
        let losing = FuturesPosition {
            mark_price: 2_050.0,
            ..position(-0.02)
        };
        assert!(!lock_due(&losing, 10.0, &p));
        let long = FuturesPosition {
            mark_price: 2_100.0,
            ..position(0.02)
        };
        assert!(lock_due(&long, 90.0, &p));
        assert!(!lock_due(&long, 10.0, &p));
        assert!(!lock_due(&short, 10.0, &StrategyParams::default()));
    }

    #[test]
    fn a_lock_is_remembered_until_the_pair_is_flat() {
        let dir = std::env::temp_dir().join(format!("tempest-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(LOCK_FILE);
        let short = position(-0.02);
        assert!(!lock_done(&file, &short));
        mark_locked(&file, &short);
        assert!(lock_done(&file, &short));
        clear_locks(&file, "BTCUSDC");
        assert!(lock_done(&file, &short));
        clear_locks(&file, "ETHUSDC");
        assert!(!lock_done(&file, &short));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn locking_sells_half_reduce_only() {
        let ex = Fake::default();
        let short = FuturesPosition {
            mark_price: 1_900.0,
            ..position(-0.1)
        };
        lock_position(&ex, &eth("ETHUSDC"), &short, 0.5, 10.0, &quiet())
            .await
            .unwrap();
        assert_eq!(ex.log(), vec!["market BUY 0.05 reduce"]);
    }

    #[tokio::test]
    async fn with_a_trailing_stop_an_entry_gets_no_target() {
        let ex = Fake {
            fill_price: 2_000.0,
            ..Default::default()
        };
        let plan = EntryPlan { quantity: 0.025 };
        open_position(
            &ex,
            &eth("ETHUSDC"),
            true,
            plan,
            2_040.0,
            false,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        assert_eq!(ex.log(), vec!["market SELL 0.025", "trigger Stop BUY 2040"]);
    }

    #[tokio::test]
    async fn the_break_even_rule_moves_a_losing_stop_to_the_entry() {
        let ex = Fake::default();
        ex.triggers.lock().unwrap().push(TriggerOrder {
            id: 7,
            kind: Some(TriggerKind::Stop),
            side: Side::Buy,
            trigger_price: 2_100.0,
            quantity: 0.0,
        });
        let short = FuturesPosition {
            mark_price: 1_900.0,
            ..position(-0.02)
        };
        move_stop_to_entry(&ex, &eth("ETHUSDC"), &short, &quiet(), &NO_WAIT)
            .await
            .unwrap();
        // The venue allows one close-position stop per side: old out, new in.
        assert_eq!(ex.log(), vec!["cancel 7", "trigger Stop BUY 2000"]);
    }

    /// A short from 2000 with its stop at 2100 (id 7), marked at 1900: far
    /// enough in profit for the break-even rule at 20x.
    fn short_due_for_break_even(ex: &Fake) -> FuturesPosition {
        ex.triggers.lock().unwrap().push(TriggerOrder {
            id: 7,
            kind: Some(TriggerKind::Stop),
            side: Side::Buy,
            trigger_price: 2_100.0,
            quantity: 0.0,
        });
        FuturesPosition {
            mark_price: 1_900.0,
            ..position(-0.02)
        }
    }

    fn stops_on(ex: &Fake) -> Vec<f64> {
        ex.triggers
            .lock()
            .unwrap()
            .iter()
            .filter(|o| o.kind == Some(TriggerKind::Stop))
            .map(|o| o.trigger_price)
            .collect()
    }

    #[tokio::test]
    async fn a_rate_limited_break_even_stop_is_retried_until_it_goes_in() {
        let ex = Fake::default();
        *ex.stop_failures.lock().unwrap() = 2;
        let short = short_due_for_break_even(&ex);
        move_stop_to_entry(&ex, &eth("ETHUSDC"), &short, &quiet(), &NO_WAIT)
            .await
            .unwrap();
        assert_eq!(
            ex.log(),
            vec![
                "cancel 7",
                "trigger Stop BUY 2000",
                "trigger Stop BUY 2000",
                "trigger Stop BUY 2000",
            ]
        );
        assert_eq!(stops_on(&ex), vec![2_000.0]);
    }

    #[tokio::test]
    async fn a_refused_break_even_stop_puts_the_old_one_back() {
        let ex = Fake {
            reject_stop_at: Some(2_000.0),
            ..Default::default()
        };
        let short = short_due_for_break_even(&ex);
        let err = move_stop_to_entry(&ex, &eth("ETHUSDC"), &short, &quiet(), &NO_WAIT)
            .await
            .unwrap_err();
        assert!(err.contains("old stop 2100 restored"), "{err}");
        assert!(!err.starts_with(NO_STOP), "{err}");
        assert_eq!(
            ex.log(),
            vec![
                "cancel 7",
                "trigger Stop BUY 2000",
                "trigger Stop BUY 2000",
                "trigger Stop BUY 2000",
                "trigger Stop BUY 2000",
                "trigger Stop BUY 2100",
            ]
        );
        assert_eq!(stops_on(&ex), vec![2_100.0]);
    }

    #[tokio::test]
    async fn a_rate_limited_restore_is_retried_too() {
        // The new level is refused outright and the first two attempts at
        // putting the old one back hit the rate limit.
        let ex = Fake {
            reject_stop_at: Some(2_000.0),
            stop_failures: Mutex::new(2),
            ..Default::default()
        };
        let short = short_due_for_break_even(&ex);
        let err = move_stop_to_entry(&ex, &eth("ETHUSDC"), &short, &quiet(), &NO_WAIT)
            .await
            .unwrap_err();
        assert!(err.contains("old stop 2100 restored"), "{err}");
        assert_eq!(stops_on(&ex), vec![2_100.0]);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_position_left_without_a_stop_alerts_the_owner_and_gets_one_next_cycle() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Every attempt at the new stop and at restoring the old one is
        // rate-limited: four of each.
        let ex = Fake::default();
        *ex.stop_failures.lock().unwrap() = 8;
        let short = short_due_for_break_even(&ex);
        ex.positions.lock().unwrap().push(short);
        ex.triggers.lock().unwrap().push(order(
            8,
            Some(TriggerKind::TakeProfit),
            Side::Buy,
            1_800.0,
        ));
        let config = test_config();
        let params = StrategyParams {
            breakeven_roi_pct: 100.0,
            partial_tp_share: 0.0,
            lock_rsi: 0.0,
            lock_share: 0.0,
            entry_rsi_1h: 0.0,
            entry_volume_mult: 0.0,
            ..StrategyParams::default()
        };
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        let notifier = quiet();

        // Not an Err: a rate-limit error here would pause the loop with the
        // position unprotected.
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &notifier,
            &params,
            no_wallet(),
            &mut owned_eth(),
        )
        .await
        .unwrap();
        assert!(stops_on(&ex).is_empty(), "the failure under test");
        let alerts = notifier.sent();
        assert_eq!(alerts.len(), 1, "{alerts:?}");
        assert!(alerts[0].contains("*ETHUSDC* has NO STOP"), "{alerts:?}");
        assert!(alerts[0].contains("NOT RESTORED"), "{alerts:?}");

        // The next cycle finds the position bare and protects it first.
        let before = ex.log().len();
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &notifier,
            &params,
            no_wallet(),
            &mut owned_eth(),
        )
        .await
        .unwrap();
        // No ATR from one candle: 2% above the 1900 mark.
        assert_eq!(
            ex.log()[before..],
            ["klines ETHUSDC", "klines ETHUSDC", "trigger Stop BUY 1938"]
        );
        assert_eq!(stops_on(&ex), vec![1_938.0]);
    }

    #[tokio::test]
    async fn an_emergency_stop_that_never_goes_in_is_not_a_rate_limit() {
        let ex = Fake::default();
        *ex.stop_failures.lock().unwrap() = 4;
        let err = ensure_stop(
            &ex,
            &eth("ETHUSDC"),
            &position(0.02),
            None,
            1.5,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap_err();
        assert!(err.starts_with(NO_STOP), "{err}");
        assert!(err.contains("-1003"), "{err}");
        assert_eq!(ex.log().len(), 4, "retried: {:?}", ex.log());
    }

    // ----- the target of an open position -----

    fn order(id: u64, kind: Option<TriggerKind>, side: Side, trigger_price: f64) -> TriggerOrder {
        TriggerOrder {
            id,
            kind,
            side,
            trigger_price,
            quantity: 0.0,
        }
    }

    /// The Fake with these orders resting.
    fn resting(orders: Vec<TriggerOrder>) -> Fake {
        let ex = Fake::default();
        *ex.triggers.lock().unwrap() = orders;
        ex
    }

    /// A position in a pair no other test uses: what has been reported once
    /// is remembered per pair for the whole process.
    fn position_in(symbol: &str, amount: f64) -> FuturesPosition {
        FuturesPosition {
            symbol: symbol.into(),
            ..position(amount)
        }
    }

    #[tokio::test]
    async fn a_missing_target_is_placed_once_at_2r_from_the_entry() {
        let f = eth("ETHUSDC");
        // Long from 2000, stop 40 below: target 80 above.
        let ex = resting(vec![order(7, Some(TriggerKind::Stop), Side::Sell, 1_960.0)]);
        let notifier = quiet();
        ensure_target(&ex, &f, &position(0.02), &notifier)
            .await
            .unwrap();
        // The next cycle sees it resting and adds nothing.
        ensure_target(&ex, &f, &position(0.02), &notifier)
            .await
            .unwrap();
        assert_eq!(ex.log(), vec!["trigger TakeProfit SELL 2080"]);
        let sent = notifier.sent();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("placed one at `2080`"), "{sent:?}");

        // Short from 2000, stop 40 above: target 80 below.
        let ex = resting(vec![order(7, Some(TriggerKind::Stop), Side::Buy, 2_040.0)]);
        ensure_target(&ex, &f, &position(-0.02), &quiet())
            .await
            .unwrap();
        assert_eq!(ex.log(), vec!["trigger TakeProfit BUY 1920"]);
    }

    #[tokio::test]
    async fn the_target_is_the_one_the_entry_would_have_placed() {
        // Same fill and stop as `a_long_gets_a_stop_below_and_a_2r_target_above`,
        // but the target is refused at entry.
        let ex = Fake {
            fill_price: 2_000.0,
            target_error: Some("Binance API error -1001: Internal error".into()),
            ..Default::default()
        };
        let f = eth("ETHUSDC");
        open_position(
            &ex,
            &f,
            false,
            EntryPlan { quantity: 0.025 },
            1_960.0,
            true,
            &quiet(),
            &NO_WAIT,
        )
        .await
        .unwrap();
        let ex = Fake {
            target_error: None,
            ..ex
        };
        ensure_target(&ex, &f, &position(0.025), &quiet())
            .await
            .unwrap();
        assert_eq!(
            ex.log(),
            vec![
                "market BUY 0.025",
                "trigger Stop SELL 1960",
                "trigger TakeProfit SELL 2080",
                "trigger TakeProfit SELL 2080",
            ]
        );
    }

    #[tokio::test]
    async fn an_existing_target_is_never_touched() {
        let f = eth("ETHUSDC");
        let stop = order(7, Some(TriggerKind::Stop), Side::Sell, 1_960.0);
        // The owner's own target, nowhere near 2R.
        let ex = resting(vec![
            stop.clone(),
            order(8, Some(TriggerKind::TakeProfit), Side::Sell, 2_500.0),
        ]);
        ensure_target(&ex, &f, &position(0.02), &quiet())
            .await
            .unwrap();
        assert!(ex.log().is_empty(), "{:?}", ex.log());

        // A type the bot never places, triggering in profit: also a target.
        let ex = resting(vec![stop.clone(), order(9, None, Side::Sell, 2_300.0)]);
        ensure_target(&ex, &f, &position(0.02), &quiet())
            .await
            .unwrap();
        assert!(ex.log().is_empty(), "{:?}", ex.log());

        // A target on the other side belongs to no long: one is placed.
        let ex = resting(vec![
            stop,
            order(8, Some(TriggerKind::TakeProfit), Side::Buy, 1_900.0),
        ]);
        ensure_target(&ex, &f, &position(0.02), &quiet())
            .await
            .unwrap();
        assert_eq!(ex.log(), vec!["trigger TakeProfit SELL 2080"]);
    }

    #[tokio::test]
    async fn a_stop_at_or_past_the_entry_gets_no_guessed_target() {
        let f = eth("BEUSDC");
        let notifier = quiet();
        for stop in [2_000.0, 1_990.0] {
            // A short whose stop the break-even rule (or the owner) moved.
            let ex = resting(vec![order(7, Some(TriggerKind::Stop), Side::Buy, stop)]);
            let short = position_in("BEUSDC", -0.02);
            ensure_target(&ex, &f, &short, &notifier).await.unwrap();
            ensure_target(&ex, &f, &short, &notifier).await.unwrap();
            assert!(ex.log().is_empty(), "{:?}", ex.log());
        }
        // Said once, not on each of the four cycles.
        let sent = notifier.sent();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("*BEUSDC* has no target"), "{sent:?}");
        assert!(sent[0].contains("original risk is not known"), "{sent:?}");
    }

    #[tokio::test]
    async fn a_position_without_a_stop_gets_no_target_from_here() {
        let ex = Fake::default();
        ensure_target(&ex, &eth("ETHUSDC"), &position(0.02), &quiet())
            .await
            .unwrap();
        assert!(ex.log().is_empty(), "{:?}", ex.log());
    }

    #[tokio::test]
    async fn a_target_the_price_has_already_passed_is_not_placed() {
        let ex = resting(vec![order(7, Some(TriggerKind::Stop), Side::Sell, 1_960.0)]);
        let long = FuturesPosition {
            mark_price: 2_085.0,
            ..position_in("PASTUSDC", 0.02)
        };
        ensure_target(&ex, &eth("PASTUSDC"), &long, &quiet())
            .await
            .unwrap();
        assert!(ex.log().is_empty(), "{:?}", ex.log());
    }

    #[tokio::test]
    async fn a_refused_target_is_reported_once_and_does_not_stop_the_cycle() {
        let ex = Fake {
            target_error: Some("Binance API error -4130: already exists".into()),
            ..resting(vec![order(7, Some(TriggerKind::Stop), Side::Sell, 1_960.0)])
        };
        let f = eth("REFUSDC");
        let long = position_in("REFUSDC", 0.02);
        let notifier = quiet();
        ensure_target(&ex, &f, &long, &notifier).await.unwrap();
        ensure_target(&ex, &f, &long, &notifier).await.unwrap();
        assert_eq!(ex.log().len(), 2, "tried each cycle: {:?}", ex.log());
        assert_eq!(notifier.sent().len(), 1, "{:?}", notifier.sent());

        // A rate limit is the cycle's to back off from.
        let ex = Fake {
            target_error: Some("Binance API error -1003: Too many requests".into()),
            ..resting(vec![order(7, Some(TriggerKind::Stop), Side::Sell, 1_960.0)])
        };
        let err = ensure_target(&ex, &f, &long, &quiet()).await.unwrap_err();
        assert!(is_rate_limited(&err), "{err}");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_cycle_restores_the_target_before_the_break_even_rule_moves_the_stop() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // A short from 2000, stop 2100, no target, and far enough in profit
        // for break-even in this same cycle.
        let ex = Fake::default();
        let short = short_due_for_break_even(&ex);
        ex.positions.lock().unwrap().push(short);
        let params = StrategyParams {
            breakeven_roi_pct: 100.0,
            partial_tp_share: 0.0,
            lock_rsi: 0.0,
            lock_share: 0.0,
            entry_rsi_1h: 0.0,
            entry_volume_mult: 0.0,
            ..StrategyParams::default()
        };
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        run_cycle(
            &ex,
            &test_config(),
            20,
            &mut risk,
            &quiet(),
            &params,
            no_wallet(),
            &mut owned_eth(),
        )
        .await
        .unwrap();
        assert_eq!(
            ex.log(),
            vec![
                "klines ETHUSDC",
                "klines ETHUSDC",
                "trigger TakeProfit BUY 1800",
                "cancel 7",
                "trigger Stop BUY 2000",
            ]
        );
    }

    #[tokio::test]
    async fn a_stop_already_at_the_entry_is_left_alone() {
        let ex = Fake::default();
        ex.triggers.lock().unwrap().push(TriggerOrder {
            id: 8,
            kind: Some(TriggerKind::Stop),
            side: Side::Buy,
            trigger_price: 1_999.9,
            quantity: 0.0,
        });
        let short = FuturesPosition {
            mark_price: 1_900.0,
            ..position(-0.02)
        };
        move_stop_to_entry(&ex, &eth("ETHUSDC"), &short, &quiet(), &NO_WAIT)
            .await
            .unwrap();
        assert!(ex.log().is_empty());
    }

    #[tokio::test]
    async fn closing_a_short_buys_back_reduce_only_and_clears_its_own_orders() {
        let ex = Fake {
            fill_price: 1_900.0,
            ..Default::default()
        };
        ex.triggers.lock().unwrap().push(stop_at(7, 2_100.0));
        close_position(&ex, &position(-0.02), "test", false, &quiet())
            .await
            .unwrap();
        assert_eq!(ex.log(), vec!["market BUY 0.02 reduce", "cancel 7"]);
    }

    #[tokio::test]
    async fn hedge_mode_refuses_to_start() {
        let ex = Fake {
            hedge: true,
            ..Default::default()
        };
        let config = test_config();
        let settings = FuturesSettings {
            base_url: String::new(),
            leverage: 3,
        };
        let err = startup(&ex, &config, &settings).await.unwrap_err();
        assert!(err.contains("hedge mode"), "{err}");
        assert!(ex.log().is_empty(), "nothing set on a refused account");
    }

    #[tokio::test]
    async fn startup_flags_pairs_too_big_to_trade_and_touches_no_leverage() {
        let ex = Fake::default();
        let mut config = test_config();
        config.trading_pairs = vec!["ETHUSDC".into()];
        let settings = FuturesSettings {
            base_url: String::new(),
            leverage: 3,
        };
        let (equity, report) = startup(&ex, &config, &settings).await.unwrap();
        assert_eq!(equity, 100.0);
        assert_eq!(ex.log(), vec!["klines ETHUSDC"]);
        assert!(
            report.contains("*ETHUSDC*: smallest order `20.00`"),
            "{report}"
        );

        let settings = FuturesSettings {
            base_url: String::new(),
            leverage: 1,
        };
        let poor = Fake::default();
        let mut tiny = test_config();
        tiny.trading_pairs = vec!["ETHUSDC".into()];
        // 0.95 x 1 x 100 = 95 can hold a 20 order; it trades.
        let (_, report) = startup(&poor, &tiny, &settings).await.unwrap();
        assert!(!report.contains("will not trade"), "{report}");
    }

    // ----- decisions -----

    fn snap() -> IndicatorSnapshot {
        IndicatorSnapshot {
            ema_50: 2_000.0,
            ema_200: 2_100.0,
            rsi_14: 55.0,
            macd_line: -1.0,
            macd_signal: 0.0,
            macd_histogram: -1.0,
            macd_crossed_bullish_recently: false,
            current_price: 1_950.0,
            swing_low: 1_800.0,
            macd_crossed_bearish_recently: true,
            swing_high: 2_020.0,
            atr_14: 40.0,
        }
    }

    #[test]
    fn a_flat_pair_in_a_downtrend_opens_a_short() {
        let p = StrategyParams::default();
        assert_eq!(
            decide(StrategyKind::TrendPullback, None, &snap(), &[], &p),
            Action::OpenShort { stop: 2_020.0 }
        );
    }

    #[test]
    fn a_short_is_held_by_short_rules_and_a_long_closed_by_long_rules() {
        let p = StrategyParams::default();
        let short = position(-0.02);
        let long = position(0.02);
        // Below EMA50: the short holds, the long's trend has broken.
        assert_eq!(
            decide(StrategyKind::TrendPullback, Some(&short), &snap(), &[], &p),
            Action::Hold
        );
        assert_eq!(
            decide(StrategyKind::TrendPullback, Some(&long), &snap(), &[], &p),
            Action::Close
        );
        // Back above EMA50: the short is covered.
        let mut above = snap();
        above.current_price = 2_050.0;
        assert_eq!(
            decide(StrategyKind::TrendPullback, Some(&short), &above, &[], &p),
            Action::Close
        );
    }

    #[test]
    fn rounding_never_moves_a_level_toward_the_market() {
        let f = eth("ETHUSDC");
        assert_eq!(round_away(&f, 2_040.004, true), 2_040.01);
        assert_eq!(round_away(&f, 2_040.004, false), 2_040.0);
        assert_eq!(round_away(&f, 2_040.0, true), 2_040.0);
    }

    // ----- profit withdrawal and top-up -----

    #[derive(Default)]
    struct FakeWallet {
        log: Mutex<Vec<String>>,
        spot_usdc: f64,
        transfer_error: Option<String>,
        buy_error: Option<String>,
        min_notional: f64,
        price: f64,
        sell_error: Option<String>,
    }

    impl FakeWallet {
        fn log(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }
    }

    impl WalletExchange for FakeWallet {
        async fn spot_free(&self, _: &str) -> Result<f64, String> {
            Ok(self.spot_usdc)
        }
        async fn universal_transfer(
            &self,
            direction: crate::exchange::TransferDirection,
            asset: &str,
            amount: f64,
        ) -> Result<u64, String> {
            if let Some(e) = &self.transfer_error {
                return Err(e.clone());
            }
            self.log
                .lock()
                .unwrap()
                .push(format!("transfer {} {asset} {amount}", direction.wire()));
            Ok(7)
        }
        async fn spot_price(&self, _: &str) -> Result<f64, String> {
            Ok(self.price)
        }
        async fn sell_base(&self, symbol: &str, quantity: f64) -> Result<OrderOutcome, String> {
            if let Some(e) = &self.sell_error {
                return Err(e.clone());
            }
            self.log
                .lock()
                .unwrap()
                .push(format!("sell {symbol} {quantity}"));
            Ok(OrderOutcome {
                symbol: symbol.into(),
                side: Side::Sell,
                filled_quantity: quantity,
                average_price: self.price,
                fills: Vec::new(),
            })
        }
        async fn spot_filters(&self, symbol: &str) -> Result<SymbolFilters, String> {
            Ok(SymbolFilters {
                min_notional: self.min_notional,
                ..eth(symbol)
            })
        }
        async fn buy_with_quote(&self, symbol: &str, quote: f64) -> Result<OrderOutcome, String> {
            if let Some(e) = &self.buy_error {
                return Err(e.clone());
            }
            self.log
                .lock()
                .unwrap()
                .push(format!("buy {symbol} {quote}"));
            Ok(OrderOutcome {
                symbol: symbol.into(),
                side: Side::Buy,
                filled_quantity: 0.5,
                average_price: 100.0,
                fills: Vec::new(),
            })
        }
    }

    fn no_wallet() -> Option<&'static mut Wallet<FakeWallet>> {
        None
    }

    fn acct(equity: f64, available: f64) -> FuturesAccount {
        FuturesAccount { equity, available }
    }

    fn skim_cfg(buy: &str) -> wallet::WalletConfig {
        wallet::WalletConfig::new(Some(200.0), 100.0, buy, None, 0.0)
    }

    fn topup_cfg() -> wallet::WalletConfig {
        wallet::WalletConfig::new(None, 0.0, "", Some(50.0), 100.0)
    }

    const NOW: u64 = 1_800_000_000_000;

    #[allow(clippy::too_many_arguments)]
    async fn move_money(
        w: &FakeWallet,
        ex: &Fake,
        cfg: &wallet::WalletConfig,
        state: &mut wallet::WalletState,
        account: FuturesAccount,
        positions: &[FuturesPosition],
        risk: &mut RiskManager,
        notifier: &Notifier,
    ) -> Moved {
        move_money_at(w, ex, cfg, state, account, positions, risk, notifier, NOW).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn move_money_at(
        w: &FakeWallet,
        ex: &Fake,
        cfg: &wallet::WalletConfig,
        state: &mut wallet::WalletState,
        account: FuturesAccount,
        positions: &[FuturesPosition],
        risk: &mut RiskManager,
        notifier: &Notifier,
        now_ms: u64,
    ) -> Moved {
        wallet::run(
            w, ex, cfg, state, account, positions, risk, notifier, now_ms,
        )
        .await
    }

    #[tokio::test]
    async fn profit_above_the_threshold_leaves_the_keep_amount() {
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(250.0, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &skim_cfg(""),
            &mut Default::default(),
            acct(250.0, 250.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Skimmed(150.0));
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN USDC 150"]);
    }

    #[tokio::test]
    async fn nothing_moves_at_or_below_the_threshold() {
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(200.0, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &skim_cfg(""),
            &mut Default::default(),
            acct(200.0, 200.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing);
        assert!(w.log().is_empty());
    }

    #[tokio::test]
    async fn nothing_moves_while_a_position_is_open() {
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(500.0, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &skim_cfg(""),
            &mut Default::default(),
            acct(500.0, 300.0),
            &[position(0.1)],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing);
        assert!(w.log().is_empty());
    }

    #[tokio::test]
    async fn nothing_moves_while_orders_still_rest() {
        let w = FakeWallet::default();
        let ex = resting(vec![order(1, Some(TriggerKind::Stop), Side::Sell, 1_900.0)]);
        let mut risk = RiskManager::with_risk_per_trade(500.0, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &skim_cfg(""),
            &mut Default::default(),
            acct(500.0, 500.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing);
        assert!(w.log().is_empty());
    }

    #[tokio::test]
    async fn the_amount_is_never_more_than_is_available() {
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(500.0, 0.02);
        // Equity is high but only 130 is free: 130 - 100 = 30, not 400.
        let moved = move_money(
            &w,
            &ex,
            &skim_cfg(""),
            &mut Default::default(),
            acct(500.0, 130.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Skimmed(30.0));
    }

    #[tokio::test]
    async fn small_change_is_not_moved() {
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(250.0, 0.02);
        // Equity 103 over a keep of 99 would move 4 USDC.
        let cfg = wallet::WalletConfig::new(Some(100.0), 100.0 - 1.0, "", None, 0.0);
        let moved = move_money(
            &w,
            &ex,
            &cfg,
            &mut Default::default(),
            acct(103.0, 103.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing, "4 USDC is under the minimum");
        assert!(w.log().is_empty());
    }

    #[tokio::test]
    async fn a_skim_is_not_a_loss_for_the_daily_drawdown() {
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(250.0, 0.02).with_limits(2, 0.5);
        move_money(
            &w,
            &ex,
            &skim_cfg(""),
            &mut Default::default(),
            acct(250.0, 250.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(risk.day_baseline(), 100.0);
        assert_eq!(risk.day_pnl(100.0), 0.0);
        assert!(!risk.check_drawdown(100.0));
    }

    #[tokio::test]
    async fn a_top_up_is_not_a_gain_for_the_daily_pnl() {
        let (w, ex) = (
            FakeWallet {
                spot_usdc: 500.0,
                ..Default::default()
            },
            Fake::default(),
        );
        let mut risk = RiskManager::with_risk_per_trade(30.0, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &topup_cfg(),
            &mut Default::default(),
            acct(30.0, 30.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::ToppedUp(70.0));
        assert_eq!(w.log(), ["transfer MAIN_UMFUTURE USDC 70"]);
        assert_eq!(risk.day_pnl(100.0), 0.0);
    }

    #[tokio::test]
    async fn a_top_up_uses_only_the_usdc_that_is_in_spot() {
        let (w, ex) = (
            FakeWallet {
                spot_usdc: 12.34,
                ..Default::default()
            },
            Fake::default(),
        );
        let mut risk = RiskManager::with_risk_per_trade(30.0, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &topup_cfg(),
            &mut Default::default(),
            acct(30.0, 30.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::ToppedUp(12.34));
        // Only the transfer: no order of any kind to raise cash.
        assert_eq!(w.log(), ["transfer MAIN_UMFUTURE USDC 12.34"]);
    }

    #[tokio::test]
    async fn no_top_up_with_nothing_in_spot_or_above_the_threshold() {
        let ex = Fake::default();
        let mut risk = RiskManager::with_risk_per_trade(30.0, 0.02);
        let empty = FakeWallet::default();
        let none = move_money(
            &empty,
            &ex,
            &topup_cfg(),
            &mut Default::default(),
            acct(30.0, 30.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(none, Moved::Nothing);
        let rich = FakeWallet {
            spot_usdc: 500.0,
            ..Default::default()
        };
        let above = move_money(
            &rich,
            &ex,
            &topup_cfg(),
            &mut Default::default(),
            acct(50.0, 50.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(above, Moved::Nothing);
        assert!(rich.log().is_empty() && empty.log().is_empty());
    }

    #[tokio::test]
    async fn a_missing_permission_is_said_once_and_switches_the_feature_off_for_the_day() {
        let w = FakeWallet {
            transfer_error: Some(
                "Binance API error -2015: Invalid API-key, IP, or permissions for action.".into(),
            ),
            ..Default::default()
        };
        let ex = Fake::default();
        let mut risk = RiskManager::with_risk_per_trade(250.0, 0.02);
        let notifier = quiet();
        let mut state = wallet::WalletState::default();
        for _ in 0..3 {
            let moved = move_money(
                &w,
                &ex,
                &skim_cfg(""),
                &mut state,
                acct(250.0, 250.0),
                &[],
                &mut risk,
                &notifier,
            )
            .await;
            assert_eq!(moved, Moved::Nothing);
        }
        let said = notifier.sent();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("Permit Universal Transfer"), "{said:?}");
        assert_eq!(
            risk.net_cash_flow(),
            0.0,
            "a refused transfer is no cash flow"
        );
    }

    #[tokio::test]
    async fn another_failure_waits_instead_of_retrying_every_cycle() {
        let w = FakeWallet {
            transfer_error: Some("Binance API error -1000: boom".into()),
            ..Default::default()
        };
        let ex = Fake::default();
        let mut risk = RiskManager::with_risk_per_trade(250.0, 0.02);
        let notifier = quiet();
        let mut state = wallet::WalletState::default();
        for _ in 0..3 {
            move_money(
                &w,
                &ex,
                &skim_cfg(""),
                &mut state,
                acct(250.0, 250.0),
                &[],
                &mut risk,
                &notifier,
            )
            .await;
        }
        assert_eq!(notifier.sent().len(), 1, "{:?}", notifier.sent());
    }

    #[tokio::test]
    async fn coins_are_bought_with_the_skimmed_amount_by_weight() {
        let (w, ex) = (
            FakeWallet {
                min_notional: 5.0,
                ..Default::default()
            },
            Fake::default(),
        );
        let mut risk = RiskManager::with_risk_per_trade(250.0, 0.02);
        let notifier = quiet();
        let moved = move_money(
            &w,
            &ex,
            &skim_cfg("BNB:50,ETH:50"),
            &mut Default::default(),
            acct(250.0, 250.0),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        assert_eq!(moved, Moved::Skimmed(150.0));
        assert_eq!(
            w.log(),
            [
                "transfer UMFUTURE_MAIN USDC 150",
                "buy BNBUSDC 75",
                "buy ETHUSDC 75"
            ]
        );
    }

    #[tokio::test]
    async fn weights_under_100_leave_the_rest_as_usdc() {
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(250.0, 0.02);
        move_money(
            &w,
            &ex,
            &skim_cfg("BNB:20"),
            &mut Default::default(),
            acct(250.0, 250.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(
            w.log(),
            ["transfer UMFUTURE_MAIN USDC 150", "buy BNBUSDC 30"]
        );
    }

    #[tokio::test]
    async fn a_share_under_the_spot_minimum_stays_as_usdc() {
        let (w, ex) = (
            FakeWallet {
                min_notional: 100.0,
                ..Default::default()
            },
            Fake::default(),
        );
        let mut risk = RiskManager::with_risk_per_trade(250.0, 0.02);
        let notifier = quiet();
        let moved = move_money(
            &w,
            &ex,
            &skim_cfg("BNB:50,ETH:50"),
            &mut Default::default(),
            acct(250.0, 250.0),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        // 75 each is under the 100 minimum: no order, the money is in spot.
        assert_eq!(moved, Moved::Skimmed(150.0));
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN USDC 150"]);
        assert!(
            notifier.sent()[0].contains("under the minimum"),
            "{:?}",
            notifier.sent()
        );
    }

    #[tokio::test]
    async fn a_failed_buy_keeps_the_withdrawal_and_does_not_stop_the_bot() {
        let w = FakeWallet {
            buy_error: Some(
                "Binance API error -2015: Invalid API-key, IP, or permissions for action.".into(),
            ),
            ..Default::default()
        };
        let ex = Fake::default();
        let mut risk = RiskManager::with_risk_per_trade(250.0, 0.02);
        let notifier = quiet();
        let mut state = wallet::WalletState::default();
        let moved = move_money(
            &w,
            &ex,
            &skim_cfg("BNB:50,ETH:50"),
            &mut state,
            acct(250.0, 250.0),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        assert_eq!(moved, Moved::Skimmed(150.0), "the transfer stands");
        assert_eq!(risk.net_cash_flow(), -150.0);
        let said = notifier.sent().join("\n");
        assert!(said.contains("Enable Spot & Margin Trading"), "{said}");
        assert_eq!(said.matches("Key lacks permission").count(), 1, "{said}");
    }

    /// An EEA credits account: BNB is the collateral, 210.58 of equity, keep 200.
    fn bnb_cfg(to: &str, buy: &str) -> wallet::WalletConfig {
        wallet::WalletConfig::new(Some(205.0), 200.0, buy, None, 0.0).with_skim_asset("bnb", to)
    }

    fn bnb_world() -> (FakeWallet, Fake) {
        (
            FakeWallet {
                price: 600.0,
                min_notional: 5.0,
                ..Default::default()
            },
            Fake {
                held: 0.3584,
                ..Default::default()
            },
        )
    }

    #[tokio::test]
    async fn collateral_over_the_keep_amount_is_transferred_and_sold_for_usdc() {
        let (w, ex) = bnb_world();
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &bnb_cfg("USDC", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        // 10.58 * 0.98 / 600 = 0.01728 BNB; spot step 0.001 sells 0.017.
        assert_eq!(
            w.log(),
            ["transfer UMFUTURE_MAIN BNB 0.01728", "sell BNBUSDC 0.017"]
        );
        assert!(
            matches!(moved, Moved::Skimmed(v) if (v - 10.368).abs() < 1e-3),
            "{moved:?}"
        );
        // Recorded as money out, so it is not a loss.
        assert!((risk.day_baseline() - (210.58 - 10.368)).abs() < 1e-3);
    }

    #[tokio::test]
    async fn the_skim_is_booked_at_what_the_account_actually_lost() {
        let (w, ex) = bnb_world();
        // Collateral counts at a 5 % haircut: the equity fell by 9.85, not 10.37.
        *ex.account_after.lock().unwrap() = Some(acct(210.58 - 9.85, 200.0));
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        move_money(
            &w,
            &ex,
            &bnb_cfg("", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert!(
            (risk.net_cash_flow() + 9.85).abs() < 1e-9,
            "{}",
            risk.net_cash_flow()
        );
    }

    #[tokio::test]
    async fn without_skim_to_the_collateral_stays_in_spot_unsold() {
        let (w, ex) = bnb_world();
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        move_money(
            &w,
            &ex,
            &bnb_cfg("", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN BNB 0.01728"]);
    }

    #[tokio::test]
    async fn never_more_collateral_than_the_wallet_holds() {
        let (w, mut ex) = bnb_world();
        ex.held = 0.01;
        let mut risk = RiskManager::with_risk_per_trade(500.0, 0.02);
        move_money(
            &w,
            &ex,
            &bnb_cfg("", ""),
            &mut Default::default(),
            acct(500.0, 500.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        // 0.01 BNB is 6 USD: over the minimum, and all there is.
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN BNB 0.01"]);
    }

    #[tokio::test]
    async fn a_collateral_skim_waits_for_open_positions_and_small_excess() {
        let (w, ex) = bnb_world();
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let mut state = wallet::WalletState::default();
        let open = move_money(
            &w,
            &ex,
            &bnb_cfg("USDC", ""),
            &mut state,
            acct(210.58, 150.0),
            &[position(0.1)],
            &mut risk,
            &quiet(),
        )
        .await;
        // Over the threshold, but 4.9 * 0.98 is under the 5 USD minimum.
        let cfg = wallet::WalletConfig::new(Some(201.0), 200.0, "", None, 0.0)
            .with_skim_asset("BNB", "USDC");
        let small = move_money(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(204.9, 204.9),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!((open, small), (Moved::Nothing, Moved::Nothing));
        assert!(w.log().is_empty());
    }

    #[tokio::test]
    async fn a_sale_under_the_spot_minimum_leaves_the_collateral_in_spot() {
        let (mut w, ex) = bnb_world();
        w.min_notional = 50.0;
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let notifier = quiet();
        let moved = move_money(
            &w,
            &ex,
            &bnb_cfg("USDC", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        assert!(matches!(moved, Moved::Skimmed(_)));
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN BNB 0.01728"]);
        assert!(
            notifier.sent()[0].contains("stays in spot"),
            "{:?}",
            notifier.sent()
        );
    }

    #[tokio::test]
    async fn a_failed_sale_keeps_the_transfer_and_does_not_stop_the_bot() {
        let (mut w, ex) = bnb_world();
        w.sell_error =
            Some("Binance API error -2015: Invalid API-key, IP, or permissions for action.".into());
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let notifier = quiet();
        let moved = move_money(
            &w,
            &ex,
            &bnb_cfg("USDC", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        assert!(matches!(moved, Moved::Skimmed(_)));
        assert!(risk.net_cash_flow() < 0.0);
        assert!(notifier
            .sent()
            .join("\n")
            .contains("Enable Spot & Margin Trading"));
    }

    #[tokio::test]
    async fn coins_are_bought_with_what_the_sale_gave() {
        let (w, ex) = bnb_world();
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        move_money(
            &w,
            &ex,
            &bnb_cfg("USDC", "ETH:50"),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        // 0.017 BNB at 600 = 10.2 USDC; half is 5.1.
        assert_eq!(
            w.log(),
            [
                "transfer UMFUTURE_MAIN BNB 0.01728",
                "sell BNBUSDC 0.017",
                "buy ETHUSDC 5.1"
            ]
        );
    }

    #[tokio::test]
    async fn a_second_move_waits_out_the_cooldown() {
        let (w, ex) = bnb_world();
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let mut state = wallet::WalletState::default();
        let cfg = bnb_cfg("", "");
        let first = move_money(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        // The balance has not updated yet: it still reads 210.58.
        let soon = move_money_at(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
            NOW + 5 * 60_000,
        )
        .await;
        let later = move_money_at(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
            NOW + 61 * 60_000,
        )
        .await;
        assert!(matches!(first, Moved::Skimmed(_)));
        assert_eq!(soon, Moved::Nothing);
        assert!(matches!(later, Moved::Skimmed(_)));
        assert_eq!(w.log().len(), 2, "{:?}", w.log());
    }

    #[tokio::test]
    async fn a_broken_reading_never_becomes_a_transfer() {
        let (w, ex) = bnb_world();
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        for account in [
            acct(210.58, f64::NAN),
            acct(f64::NAN, 210.58),
            acct(f64::INFINITY, f64::INFINITY),
            acct(210.58, -1.0),
        ] {
            let moved = move_money(
                &w,
                &ex,
                &bnb_cfg("USDC", ""),
                &mut Default::default(),
                account,
                &[],
                &mut risk,
                &quiet(),
            )
            .await;
            assert_eq!(moved, Moved::Nothing, "{account:?}");
        }
        let top = FakeWallet {
            spot_usdc: f64::NAN,
            ..Default::default()
        };
        let moved = move_money(
            &top,
            &ex,
            &topup_cfg(),
            &mut Default::default(),
            acct(30.0, 30.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing);
        for price in [0.0, f64::NAN, -5.0] {
            let w = FakeWallet {
                price,
                ..bnb_world().0
            };
            let moved = move_money(
                &w,
                &ex,
                &bnb_cfg("USDC", ""),
                &mut Default::default(),
                acct(210.58, 210.58),
                &[],
                &mut risk,
                &quiet(),
            )
            .await;
            assert_eq!(moved, Moved::Nothing, "price {price}");
        }
        let no_bnb = Fake {
            held: f64::NAN,
            ..Default::default()
        };
        let moved = move_money(
            &bnb_world().0,
            &no_bnb,
            &bnb_cfg("USDC", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing);
        assert!(w_log_empty(&w));
    }

    fn w_log_empty(w: &FakeWallet) -> bool {
        w.log().is_empty()
    }

    #[tokio::test]
    async fn a_lost_reply_is_confirmed_by_the_account_and_counted() {
        let (mut w, ex) = bnb_world();
        w.transfer_error = Some("HTTP error: operation timed out".into());
        // The transfer went through: equity fell by 9.9.
        *ex.account_after.lock().unwrap() = Some(acct(210.58 - 9.9, 200.0));
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &bnb_cfg("USDC", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert!(matches!(moved, Moved::Skimmed(_)), "{moved:?}");
        assert!((risk.net_cash_flow() + 9.9).abs() < 1e-9);
        assert_eq!(w.log(), ["sell BNBUSDC 0.017"], "and the sale goes on");
    }

    #[tokio::test]
    async fn a_lost_reply_with_no_fall_in_equity_is_a_failure() {
        let (mut w, ex) = bnb_world();
        w.transfer_error = Some("HTTP error: operation timed out".into());
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let notifier = quiet();
        let moved = move_money(
            &w,
            &ex,
            &bnb_cfg("USDC", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        // The fake account still reads 100, not near 210.58 - 10: no match.
        assert_eq!(moved, Moved::Nothing);
        assert_eq!(risk.net_cash_flow(), 0.0);
        assert_eq!(notifier.sent().len(), 1);
    }

    #[tokio::test]
    async fn a_lost_top_up_reply_is_confirmed_by_the_account_too() {
        let (mut w, ex) = (
            FakeWallet {
                spot_usdc: 500.0,
                ..Default::default()
            },
            Fake::default(),
        );
        w.transfer_error = Some("JSON parse error: eof".into());
        // 30 -> topped up 70: the account now reads 100.
        let mut risk = RiskManager::with_risk_per_trade(30.0, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &topup_cfg(),
            &mut Default::default(),
            acct(30.0, 30.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::ToppedUp(70.0));
        assert_eq!(risk.net_cash_flow(), 70.0);
    }

    fn temp_state(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tempest-wallet-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("wallet-state.json")
    }

    #[tokio::test]
    async fn unsold_collateral_is_remembered_across_a_restart_and_sold_later() {
        let path = temp_state("pending");
        let (mut w, ex) = bnb_world();
        w.sell_error = Some("Binance API error -1000: boom".into());
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let notifier = quiet();
        let mut state = wallet::WalletState::with_file(path.clone());
        let cfg = bnb_cfg("USDC", "");
        let moved = move_money(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        assert!(matches!(moved, Moved::Skimmed(_)));
        assert_eq!(
            w.log(),
            ["transfer UMFUTURE_MAIN BNB 0.01728"],
            "the sale failed"
        );

        // Restart: a new state reads the file. The sale now works.
        let (w2, ex2) = bnb_world();
        let mut state = wallet::WalletState::with_file(path.clone());
        let moved = move_money(
            &w2,
            &ex2,
            &cfg,
            &mut state,
            acct(200.2, 200.2),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        assert_eq!(moved, Moved::Nothing, "nothing new to move");
        // Only what the bot moved: 0.01728 rounded to the spot step.
        assert_eq!(w2.log(), ["sell BNBUSDC 0.017"]);
        assert!(
            notifier
                .sent()
                .iter()
                .any(|m| m.contains("Earlier unsold BNB sold")),
            "{:?}",
            notifier.sent()
        );

        // Sold: it stays sold after another restart.
        let (w3, ex3) = bnb_world();
        let mut state = wallet::WalletState::with_file(path);
        move_money(
            &w3,
            &ex3,
            &cfg,
            &mut state,
            acct(200.2, 200.2),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        assert!(w3.log().is_empty());
    }

    #[tokio::test]
    async fn something_that_stands_unsold_is_told_once() {
        let (mut w, ex) = bnb_world();
        w.min_notional = 50.0; // the sale is under the minimum order
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let notifier = quiet();
        let mut state = wallet::WalletState::default();
        let cfg = bnb_cfg("USDC", "");
        move_money(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        let after_skim = notifier.sent().len();
        for hours in [2, 4, 6] {
            move_money_at(
                &w,
                &ex,
                &cfg,
                &mut state,
                acct(200.2, 200.2),
                &[],
                &mut risk,
                &notifier,
                NOW + hours * 3_600_000,
            )
            .await;
        }
        assert_eq!(
            notifier.sent().len(),
            after_skim,
            "no new message: it was already told"
        );
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN BNB 0.01728"]);
    }

    #[tokio::test]
    async fn a_manual_order_on_another_pair_blocks_the_withdrawal() {
        let (w, mut ex) = bnb_world();
        ex.other_orders = 1;
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let moved = move_money(
            &w,
            &ex,
            &bnb_cfg("USDC", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing);
        assert!(w.log().is_empty());
    }

    #[tokio::test]
    async fn the_message_says_what_happened() {
        let (w, ex) = bnb_world();
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let notifier = quiet();
        move_money(
            &w,
            &ex,
            &bnb_cfg("USDC", ""),
            &mut Default::default(),
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        let msg = notifier.sent().join("\n");
        assert!(
            msg.contains(
                "Moved `0.01728` BNB (about `10.4` USD) above the `200` USD stake to spot"
            ),
            "{msg}"
        );
        assert!(msg.contains("sold `0.017` for about `10.20` USDC"), "{msg}");
        assert!(!msg.to_lowercase().contains("profit"), "{msg}");
    }

    #[test]
    fn skim_asset_and_skim_to_are_checked() {
        let base = || wallet::WalletConfig::new(Some(205.0), 200.0, "ETH:50", None, 0.0);
        assert!(
            !base().with_skim_asset("DOGE", "").is_on(),
            "not transferable"
        );
        let c = base().with_skim_asset("", "");
        assert_eq!((c.skim_asset.as_str(), c.skim_to_usdc), ("USDC", false));
        // SKIM_BUY needs USDC: dropped for BNB unless SKIM_TO=USDC.
        assert!(base().with_skim_asset("BNB", "").skim_buy.is_empty());
        assert_eq!(base().with_skim_asset("BNB", "USDC").skim_buy.len(), 1);
        // SKIM_TO is moot for USDC itself.
        assert!(!base().with_skim_asset("USDC", "USDC").skim_to_usdc);
    }

    #[test]
    fn settings_parse_and_contradictions_switch_off() {
        assert_eq!(
            wallet::parse_skim_buy("BNB:50, eth:25.5,bad,X:0"),
            vec![("BNB".to_string(), 50.0), ("ETH".to_string(), 25.5)]
        );
        // Keep must be below the threshold.
        assert!(!wallet::WalletConfig::new(Some(100.0), 100.0, "", None, 0.0).is_on());
        // Top-up target must be above its threshold.
        assert!(!wallet::WalletConfig::new(None, 0.0, "", Some(50.0), 50.0).is_on());
        // A top-up that lands above the skim line would ping-pong.
        assert!(!wallet::WalletConfig::new(Some(200.0), 100.0, "", Some(50.0), 250.0).is_on());
        // Off unless set.
        assert!(!wallet::WalletConfig::new(None, 0.0, "", None, 0.0).is_on());
    }

    // ----- half out -----

    fn half_cfg(stake: &str, step: &str, share: &str) -> wallet::WalletConfig {
        wallet::WalletConfig::new(None, 0.0, "", None, 0.0).with_half_out(stake, step, share)
    }

    fn half() -> wallet::WalletConfig {
        half_cfg("210", "150", "50")
    }

    const LATER: u64 = NOW + 2 * 3_600_000;

    /// Run one half-out cycle on a flat account with this equity.
    async fn half_cycle(
        cfg: &wallet::WalletConfig,
        state: &mut wallet::WalletState,
        equity: f64,
        now_ms: u64,
    ) -> (Moved, FakeWallet) {
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(equity, 0.02);
        let moved = move_money_at(
            &w,
            &ex,
            cfg,
            state,
            acct(equity, equity),
            &[],
            &mut risk,
            &quiet(),
            now_ms,
        )
        .await;
        (moved, w)
    }

    fn base_of(cfg: &wallet::WalletConfig, state: &mut wallet::WalletState) -> f64 {
        state.base(&cfg.half_out.unwrap())
    }

    #[tokio::test]
    async fn half_out_waits_until_equity_is_stake_plus_step() {
        let cfg = half();
        let mut state = wallet::WalletState::default();
        let (moved, w) = half_cycle(&cfg, &mut state, 359.99, NOW).await;
        assert_eq!(moved, Moved::Nothing);
        assert!(w.log().is_empty());
        let (moved, w) = half_cycle(&cfg, &mut state, 360.0, NOW).await;
        assert_eq!(moved, Moved::Skimmed(75.0));
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN USDC 75"]);
        let mut fresh = wallet::WalletState::default();
        let (moved, _) = half_cycle(&cfg, &mut fresh, 360.01, NOW).await;
        assert_eq!(moved, Moved::Skimmed(75.0), "75.005 floors to whole cents");
    }

    #[tokio::test]
    async fn half_out_example_takes_76_and_raises_the_base_to_286() {
        let cfg = half();
        let mut state = wallet::WalletState::default();
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let notifier = quiet();
        let mut risk = RiskManager::with_risk_per_trade(362.0, 0.02);
        let moved = move_money_at(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(362.0, 362.0),
            &[],
            &mut risk,
            &notifier,
            NOW,
        )
        .await;
        assert_eq!(moved, Moved::Skimmed(76.0));
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN USDC 76"]);
        assert_eq!(base_of(&cfg, &mut state), 286.0);
        assert_eq!(
            notifier.sent(),
            [
                "\u{1f4b0} Took out `76.00` USDC (50 % of `152.00` earned above the `210.00` \
                 stake) to spot; stake is now `286.00`, next withdrawal at `436.00`"
            ]
        );
        // The next one is at 436, not before.
        let (moved, _) = half_cycle(&cfg, &mut state, 435.99, LATER).await;
        assert_eq!(moved, Moved::Nothing);
        let (moved, w) = half_cycle(&cfg, &mut state, 436.0, LATER).await;
        assert_eq!(moved, Moved::Skimmed(75.0));
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN USDC 75"]);
        assert_eq!(base_of(&cfg, &mut state), 361.0);
    }

    #[tokio::test]
    async fn half_out_is_not_a_loss_for_the_daily_drawdown() {
        let cfg = half();
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(362.0, 0.02).with_limits(2, 0.5);
        move_money(
            &w,
            &ex,
            &cfg,
            &mut Default::default(),
            acct(362.0, 362.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(risk.day_baseline(), 286.0);
        assert_eq!(risk.day_pnl(286.0), 0.0);
        assert!(!risk.check_drawdown(286.0));
    }

    #[tokio::test]
    async fn the_base_survives_a_restart_and_a_new_stake_starts_over() {
        let path = temp_state("half-base");
        let cfg = half();
        let mut state = wallet::WalletState::with_file(path.clone());
        let (moved, _) = half_cycle(&cfg, &mut state, 362.0, NOW).await;
        assert_eq!(moved, Moved::Skimmed(76.0));

        // Restart: same settings, same base.
        let mut state = wallet::WalletState::with_file(path.clone());
        assert_eq!(base_of(&cfg, &mut state), 286.0);
        let (moved, _) = half_cycle(&cfg, &mut state, 400.0, LATER).await;
        assert_eq!(moved, Moved::Nothing);

        // Only step and share changed: the base stays.
        let other = half_cfg("210", "100", "25");
        let mut state = wallet::WalletState::with_file(path.clone());
        assert_eq!(base_of(&other, &mut state), 286.0);

        // A new stake starts the base over from it.
        let bigger = half_cfg("250", "150", "50");
        let mut state = wallet::WalletState::with_file(path.clone());
        assert_eq!(base_of(&bigger, &mut state), 250.0);
        let (moved, _) = half_cycle(&bigger, &mut state, 400.0, LATER).await;
        assert_eq!(moved, Moved::Skimmed(75.0));
        let mut state = wallet::WalletState::with_file(path.clone());
        assert_eq!(base_of(&bigger, &mut state), 325.0);

        // Back to the old stake: it is 210 again, not the stale 286.
        let mut state = wallet::WalletState::with_file(path);
        assert_eq!(base_of(&cfg, &mut state), 210.0);
    }

    #[tokio::test]
    async fn a_missing_or_broken_file_starts_from_the_stake() {
        let path = temp_state("half-broken");
        let cfg = half();
        let mut state = wallet::WalletState::with_file(path.clone());
        assert_eq!(base_of(&cfg, &mut state), 210.0, "no file");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"{ not json").unwrap();
        let mut state = wallet::WalletState::with_file(path.clone());
        assert_eq!(base_of(&cfg, &mut state), 210.0, "corrupt file");
        std::fs::write(
            &path,
            br#"{"pending":[],"half_out":{"base":-5.0,"stake":210.0,"step":150.0,"share_pct":50.0}}"#,
        )
        .unwrap();
        let mut state = wallet::WalletState::with_file(path.clone());
        assert_eq!(base_of(&cfg, &mut state), 210.0, "nonsense base");
        // A file from before this feature has no base.
        std::fs::write(&path, br#"{"pending":[]}"#).unwrap();
        let mut state = wallet::WalletState::with_file(path);
        assert_eq!(base_of(&cfg, &mut state), 210.0, "old file");
    }

    #[tokio::test]
    async fn losses_never_lower_the_base() {
        let cfg = half();
        let mut state = wallet::WalletState::default();
        half_cycle(&cfg, &mut state, 362.0, NOW).await;
        assert_eq!(base_of(&cfg, &mut state), 286.0);
        // The account falls to 150: the next withdrawal is still at 436.
        let (moved, _) = half_cycle(&cfg, &mut state, 150.0, LATER).await;
        assert_eq!(moved, Moved::Nothing);
        assert_eq!(base_of(&cfg, &mut state), 286.0);
        let (moved, _) = half_cycle(&cfg, &mut state, 360.0, LATER).await;
        assert_eq!(moved, Moved::Nothing);
        let (moved, _) = half_cycle(&cfg, &mut state, 436.0, LATER).await;
        assert!(matches!(moved, Moved::Skimmed(_)));
    }

    #[tokio::test]
    async fn half_out_waits_for_a_flat_account_and_the_cooldown() {
        let cfg = half();
        let mut risk = RiskManager::with_risk_per_trade(400.0, 0.02);
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let moved = move_money(
            &w,
            &ex,
            &cfg,
            &mut Default::default(),
            acct(400.0, 300.0),
            &[position(0.1)],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing, "open position");
        let ex = resting(vec![order(1, Some(TriggerKind::Stop), Side::Sell, 1_900.0)]);
        let moved = move_money(
            &w,
            &ex,
            &cfg,
            &mut Default::default(),
            acct(400.0, 400.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing, "resting order");
        let ex = Fake {
            other_orders: 1,
            ..Default::default()
        };
        let moved = move_money(
            &w,
            &ex,
            &cfg,
            &mut Default::default(),
            acct(400.0, 400.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Nothing, "regular order");
        assert!(w.log().is_empty());

        // Right after a move nothing more goes, even above the new line.
        let mut state = wallet::WalletState::default();
        half_cycle(&cfg, &mut state, 362.0, NOW).await;
        let (moved, _) = half_cycle(&cfg, &mut state, 500.0, NOW + 60_000).await;
        assert_eq!(moved, Moved::Nothing, "cooldown");
    }

    #[tokio::test]
    async fn half_out_never_takes_more_than_is_available() {
        let cfg = half();
        let (w, ex) = (FakeWallet::default(), Fake::default());
        let mut risk = RiskManager::with_risk_per_trade(362.0, 0.02);
        let mut state = wallet::WalletState::default();
        let moved = move_money(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(362.0, 30.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Skimmed(30.0));
        assert_eq!(base_of(&cfg, &mut state), 332.0, "what stays is the base");
    }

    #[tokio::test]
    async fn share_100_takes_all_the_gain_and_share_1_a_sliver() {
        let all = half_cfg("210", "150", "100");
        let mut state = wallet::WalletState::default();
        let (moved, w) = half_cycle(&all, &mut state, 362.0, NOW).await;
        assert_eq!(moved, Moved::Skimmed(152.0));
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN USDC 152"]);
        assert_eq!(base_of(&all, &mut state), 210.0, "never below the base");

        let one = half_cfg("210", "150", "1");
        let mut state = wallet::WalletState::default();
        let (moved, _) = half_cycle(&one, &mut state, 362.0, NOW).await;
        assert_eq!(moved, Moved::Nothing, "1.52 is under the minimum move");
        assert_eq!(base_of(&one, &mut state), 210.0);
        let (moved, w) = half_cycle(&one, &mut state, 800.0, NOW).await;
        assert_eq!(moved, Moved::Skimmed(5.9));
        assert_eq!(w.log(), ["transfer UMFUTURE_MAIN USDC 5.9"]);
        assert_eq!(base_of(&one, &mut state), 794.1);
    }

    #[test]
    fn half_out_settings_are_checked() {
        assert!(half().is_on());
        assert_eq!(
            half().half_out,
            Some(wallet::HalfOut {
                stake: 210.0,
                step: 150.0,
                share_pct: 50.0
            })
        );
        // Blank share is 50; nothing set is off.
        assert_eq!(half_cfg("210", "150", "").half_out.unwrap().share_pct, 50.0);
        assert!(!half_cfg("", "", "").is_on());
        for bad in ["0", "-1", "-0.5", "NaN", "inf", "abc"] {
            assert!(!half_cfg(bad, "150", "50").is_on(), "stake {bad}");
            assert!(!half_cfg("210", bad, "50").is_on(), "step {bad}");
        }
        for bad in ["0", "0.5", "-10", "101", "100.1", "NaN", "inf", "x"] {
            assert!(!half_cfg("210", "150", bad).is_on(), "share {bad}");
        }
        assert!(half_cfg("210", "150", "1").is_on());
        assert!(half_cfg("210", "150", "100").is_on());
        // Stake or step alone is not a rule.
        assert!(!half_cfg("210", "", "50").is_on());
        assert!(!half_cfg("", "150", "50").is_on());
        // A bad asset switches it off too.
        assert!(!half().with_skim_asset("DOGE", "").is_on());
    }

    #[test]
    fn half_out_clashing_with_above_or_keep_switches_the_skim_off() {
        let above = wallet::WalletConfig::new(Some(300.0), 0.0, "", None, 0.0)
            .with_half_out("210", "150", "50");
        assert!(!above.is_on());
        assert!(above.half_out.is_none() && above.skim_above.is_none());
        let keep =
            wallet::WalletConfig::new(None, 100.0, "", None, 0.0).with_half_out("210", "150", "50");
        assert!(!keep.is_on());
        // Top-up is not part of the clash and stays as set.
        let with_topup = wallet::WalletConfig::new(Some(300.0), 60.0, "", Some(50.0), 100.0)
            .with_half_out("210", "150", "50");
        assert!(with_topup.is_on());
        assert!(with_topup.half_out.is_none() && with_topup.skim_above.is_none());
        assert_eq!(with_topup.topup_below, Some(50.0));
    }

    #[tokio::test]
    async fn a_lost_reply_that_went_through_raises_the_base_from_the_account() {
        let cfg = half();
        let (mut w, ex) = (FakeWallet::default(), Fake::default());
        w.transfer_error = Some("HTTP error: operation timed out".into());
        // The transfer landed: equity fell by 74 (not quite 76).
        *ex.account_after.lock().unwrap() = Some(acct(288.0, 288.0));
        let mut risk = RiskManager::with_risk_per_trade(362.0, 0.02);
        let mut state = wallet::WalletState::default();
        let moved = move_money(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(362.0, 362.0),
            &[],
            &mut risk,
            &quiet(),
        )
        .await;
        assert_eq!(moved, Moved::Skimmed(76.0));
        assert_eq!(base_of(&cfg, &mut state), 288.0, "what the account holds");
        assert!((risk.net_cash_flow() + 74.0).abs() < 1e-9);
    }

    #[tokio::test]
    async fn a_lost_reply_that_did_not_go_through_leaves_the_base() {
        let cfg = half();
        let (mut w, ex) = (FakeWallet::default(), Fake::default());
        w.transfer_error = Some("HTTP error: operation timed out".into());
        // The account still reads the old equity: nothing left.
        *ex.account_after.lock().unwrap() = Some(acct(362.0, 362.0));
        let mut risk = RiskManager::with_risk_per_trade(362.0, 0.02);
        let mut state = wallet::WalletState::default();
        let notifier = quiet();
        let moved = move_money(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(362.0, 362.0),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        assert_eq!(moved, Moved::Nothing);
        assert_eq!(base_of(&cfg, &mut state), 210.0);
        assert_eq!(risk.net_cash_flow(), 0.0);
        // A refusal from Binance is definite too.
        w.transfer_error = Some("Binance API error -1000: boom".into());
        let moved = move_money_at(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(362.0, 362.0),
            &[],
            &mut risk,
            &notifier,
            LATER,
        )
        .await;
        assert_eq!(moved, Moved::Nothing);
        assert_eq!(base_of(&cfg, &mut state), 210.0);
    }

    #[tokio::test]
    async fn a_misreading_after_the_transfer_falls_back_to_the_nominal_amount() {
        // The fake account reads 100 afterwards: far from 286, so the nominal
        // 76 is used and the base is 362 - 76.
        let cfg = half();
        let mut state = wallet::WalletState::default();
        half_cycle(&cfg, &mut state, 362.0, NOW).await;
        assert_eq!(base_of(&cfg, &mut state), 286.0);
    }

    #[tokio::test]
    async fn half_out_in_bnb_takes_the_share_of_the_gain() {
        let cfg = half_cfg("200", "5", "50").with_skim_asset("bnb", "USDC");
        let (w, ex) = bnb_world();
        let mut risk = RiskManager::with_risk_per_trade(210.58, 0.02);
        let notifier = quiet();
        let mut state = wallet::WalletState::default();
        let moved = move_money(
            &w,
            &ex,
            &cfg,
            &mut state,
            acct(210.58, 210.58),
            &[],
            &mut risk,
            &notifier,
        )
        .await;
        // Half of 10.58 is 5.29; 98 % of it at the fake price.
        assert!(
            matches!(moved, Moved::Skimmed(v) if v < 5.29 && v > 5.0),
            "{moved:?}"
        );
        let msg = notifier.sent().join("\n");
        assert!(
            msg.contains("BNB") && msg.contains("earned above the `200.00` stake"),
            "{msg}"
        );
        assert!(base_of(&cfg, &mut state) > 204.0);
    }

    #[test]
    fn the_startup_line_names_base_and_next_level() {
        let cfg = half();
        let mut state = wallet::WalletState::default();
        let line = state.half_out_line(&cfg).unwrap();
        assert!(
            line.contains("210.00") && line.contains("360.00") && line.contains("50 %"),
            "{line}"
        );
        assert!(wallet::WalletState::default()
            .half_out_line(&skim_cfg(""))
            .is_none());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_cycle_that_moves_money_ends_before_any_entry() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ex = Fake::default();
        let config = test_config();
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        let mut w = Wallet {
            client: FakeWallet::default(),
            cfg: wallet::WalletConfig::new(Some(50.0), 20.0, "", None, 0.0),
            state: Default::default(),
        };
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &StrategyParams::default(),
            Some(&mut w),
            &mut Owned::default(),
        )
        .await
        .unwrap();
        assert_eq!(w.client.log(), ["transfer UMFUTURE_MAIN USDC 80"]);
        assert!(
            ex.log().is_empty(),
            "no entry work after a move: {:?}",
            ex.log()
        );
        assert_eq!(risk.day_baseline(), 20.0);
    }

    // ----- position ownership and the hybrid watch services -----

    /// A temporary state directory of its own.
    fn state_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn foreign_position(symbol: &str, amount: f64, mark: f64) -> FuturesPosition {
        FuturesPosition {
            symbol: symbol.into(),
            amount,
            entry_price: 2_000.0,
            mark_price: mark,
            liquidation_price: 0.0,
        }
    }

    /// Steadily rising candles ending in a close above every earlier high:
    /// a breakout long on any timeframe, with a usable ATR.
    /// The breakout series, the last candle closed a minute ago: inside the
    /// entry window (`ENTRY_FRESH_MS`), as a live signal is.
    fn breakout_candles() -> Vec<Candle> {
        breakout_candles_closing_at(now_ms() - 60_000)
    }

    /// The breakout series with its last candle closing at `last_close`, the
    /// ones before it a minute apart.
    fn breakout_candles_closing_at(last_close: u64) -> Vec<Candle> {
        (0..250u64)
            .map(|i| {
                let close = 1_000.0 + 2.0 * i as f64;
                Candle {
                    open_time: 0,
                    open: close,
                    high: close + 1.0,
                    low: close - 1.0,
                    close,
                    volume: 1.0,
                    close_time: last_close - (249 - i) * 60_000,
                }
            })
            .collect()
    }

    fn quiet_params() -> StrategyParams {
        StrategyParams {
            partial_tp_share: 0.0,
            lock_rsi: 0.0,
            lock_share: 0.0,
            entry_rsi_1h: 0.0,
            entry_volume_mult: 0.0,
            ..StrategyParams::default()
        }
    }

    fn no_orders_touched(ex: &Fake) -> bool {
        !ex.log()
            .iter()
            .any(|c| c.starts_with("market") || c.starts_with("trigger") || c.starts_with("cancel"))
    }

    #[test]
    fn the_ownership_record_survives_a_restart_and_a_bad_file() {
        let dir = state_dir("owned-file");
        let file = dir.join(OWNED_FILE);
        // Missing file: empty.
        assert!(Owned::load(file.clone()).symbols().is_empty());
        let mut owned = Owned::load(file.clone());
        owned.mark("ETHUSDC", true, 0.1 + 0.2).unwrap();
        owned.mark("BTCUSDC", false, 0.005).unwrap();
        let again = Owned::load(file.clone());
        // The same size, a smaller one, a bigger one, the other side.
        assert!(again.is_owned(&foreign_position("ETHUSDC", -(0.1 + 0.2), 1.0)));
        assert!(again.is_owned(&foreign_position("ETHUSDC", -0.1, 1.0)));
        assert!(!again.is_owned(&foreign_position("ETHUSDC", -0.31, 1.0)));
        assert!(!again.is_owned(&foreign_position("ETHUSDC", 0.1, 1.0)));
        assert!(again.is_owned(&foreign_position("BTCUSDC", 0.005, 1.0)));
        assert!(!again.is_owned(&foreign_position("BTCUSDC", 0.0051, 1.0)));
        assert!(!again.is_owned(&foreign_position("SOLUSDC", 0.001, 1.0)));
        owned.clear("ETHUSDC").unwrap();
        let once_more = Owned::load(file.clone());
        assert!(!once_more.has("ETHUSDC") && once_more.has("BTCUSDC"));
        // Garbage lines, the old two-field form and bad quantities are
        // ignored, good ones kept.
        std::fs::write(
            &file,
            "ETHUSDC LONG 0.5\nnonsense\nBNBUSDC SIDEWAYS 1\nBTCUSDC LONG\nSOLUSDC LONG abc\n\
             XRPUSDC SHORT 0\nDOGEUSDC SHORT -1\nADAUSDC LONG NaN\nLTCUSDC LONG 1 2\n\n",
        )
        .unwrap();
        let odd = Owned::load(file);
        assert_eq!(odd.symbols(), BTreeSet::from(["ETHUSDC".to_string()]));
        // A file that cannot be written is an error, and nothing is recorded.
        let mut lost = Owned::load(dir.join("missing-dir").join(OWNED_FILE));
        assert!(lost.mark("ETHUSDC", false, 1.0).is_err());
        assert!(!lost.has("ETHUSDC"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_foreign_position_is_left_alone_by_the_trading_cycle() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("foreign");
        std::env::set_var("STATE_DIR", &dir);
        // A breakout is on offer and the position has no stop: a bot that
        // treated it as its own would put a stop on it, or enter elsewhere.
        let ex = Fake {
            candles: Some(breakout_candles()),
            fill_price: 1_500.0,
            ..Default::default()
        };
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("ETHUSDC", 0.5, 1_990.0));
        let mut config = test_config();
        config.strategy = StrategyKind::Breakout;
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        let mut owned = Owned::default();
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        std::env::remove_var("STATE_DIR");
        assert!(no_orders_touched(&ex), "{:?}", ex.log());
        assert!(ex.log().is_empty(), "not even looked at: {:?}", ex.log());
        assert!(ex.triggers.lock().unwrap().is_empty());
        assert!(owned.symbols().is_empty(), "no entry, no record");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn orders_on_a_flat_pair_are_cancelled_only_when_the_bot_owned_it() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let config = test_config();
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        let rest = |ex: &Fake| ex.triggers.lock().unwrap().push(stop_at(7, 2_100.0));

        // No record: the owner's order on a flat pair stays.
        let ex = Fake::default();
        rest(&ex);
        let mut owned = Owned::default();
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        assert!(
            !ex.log().iter().any(|c| c == "cancel_all"),
            "{:?}",
            ex.log()
        );
        assert!(!owned.has("ETHUSDC"));

        // A record: its position has just gone, so what rests is cleaned up,
        // once, and the record goes with it.
        let ex = Fake::default();
        rest(&ex);
        let mut owned = owned_eth();
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        let cancels = ex.log().iter().filter(|c| *c == "cancel 7").count();
        assert_eq!(cancels, 1, "{:?}", ex.log());
        assert!(!ex.log().iter().any(|c| c == "cancel_all"));
        assert!(!owned.has("ETHUSDC"));

        // A record and nothing resting: no cancel, record still cleared.
        let ex = Fake::default();
        let mut owned = owned_eth();
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        assert!(!ex.log().iter().any(|c| c == "cancel_all"));
        assert!(!owned.has("ETHUSDC"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_entry_is_recorded_and_the_next_cycle_manages_it_as_the_bots_own() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("entry");
        std::env::set_var("STATE_DIR", &dir);
        let file = dir.join(OWNED_FILE);
        let ex = Fake {
            candles: Some(breakout_candles()),
            fill_price: 1_500.0,
            ..Default::default()
        };
        let mut config = test_config();
        config.strategy = StrategyKind::Breakout;
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
        let mut owned = Owned::load(file.clone());
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        let log = ex.log();
        let market = log.iter().position(|c| c.starts_with("market BUY"));
        assert!(market.is_some(), "a real entry went out: {log:?}");
        assert!(owned.is_owned(&foreign_position("ETHUSDC", 0.1, 1.0)));
        assert!(!owned.is_owned(&foreign_position("ETHUSDC", -0.1, 1.0)));
        // The record carries the quantity of the entry order.
        let ordered = log[market.unwrap()].split(' ').nth(2).unwrap().to_string();
        assert!(ordered.parse::<f64>().unwrap() > 0.0, "{ordered}");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            format!("ETHUSDC LONG {ordered}\n")
        );

        // The position shows up and its stop is gone: the bot puts one back,
        // as for its own position. A restart (reloading the record) too.
        ex.triggers.lock().unwrap().clear();
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("ETHUSDC", 0.1, 1_500.0));
        let mut owned = Owned::load(file);
        let before = ex.log().len();
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        std::env::remove_var("STATE_DIR");
        assert!(
            ex.log()[before..]
                .iter()
                .any(|c| c.starts_with("trigger Stop SELL")),
            "{:?}",
            &ex.log()[before..]
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_record_for_the_other_side_is_dropped_without_touching_the_position() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ex = Fake::default();
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("ETHUSDC", 0.5, 2_000.0));
        // The owner's long has a sell stop; the record's SHORT closes with buys.
        ex.triggers.lock().unwrap().push(TriggerOrder {
            side: Side::Sell,
            ..stop_at(7, 1_900.0)
        });
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        let mut owned = owned_eth(); // SHORT; the position is LONG
        run_cycle(
            &ex,
            &test_config(),
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        assert!(!owned.has("ETHUSDC"));
        assert!(ex.log().is_empty(), "{:?}", ex.log());
        assert_eq!(ex.positions.lock().unwrap().len(), 1);
        assert_eq!(ex.triggers.lock().unwrap().len(), 1);
    }

    /// Breakout setup with one ETHUSDC long of `amount`, no stop on the
    /// exchange, and a record of the bot's entry of `recorded`.
    fn sized_setup(amount: f64, recorded: f64) -> (Fake, Config, Owned) {
        let ex = Fake {
            candles: Some(breakout_candles()),
            fill_price: 1_500.0,
            ..Default::default()
        };
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("ETHUSDC", amount, 1_500.0));
        let mut config = test_config();
        config.strategy = StrategyKind::Breakout;
        let mut owned = Owned::default();
        owned.mark("ETHUSDC", false, recorded).unwrap();
        (ex, config, owned)
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_position_bigger_than_the_bot_opened_is_the_owners_and_said_once() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("bigger");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, config, mut owned) = sized_setup(0.25, 0.1);
        // The long's close-position stop: now protecting the owner's size.
        ex.triggers.lock().unwrap().push(TriggerOrder {
            side: Side::Sell,
            ..stop_at(5, 1_400.0)
        });
        let notifier = quiet();
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
        for _ in 0..2 {
            run_cycle(
                &ex,
                &config,
                20,
                &mut risk,
                &notifier,
                &quiet_params(),
                no_wallet(),
                &mut owned,
            )
            .await
            .unwrap();
        }
        std::env::remove_var("STATE_DIR");
        assert!(no_orders_touched(&ex), "{:?}", ex.log());
        assert!(!owned.has("ETHUSDC"), "the record is gone");
        let said: Vec<String> = notifier
            .sent()
            .into_iter()
            .filter(|m| m.contains("st\u{f8}rre enn det botten"))
            .collect();
        assert_eq!(said.len(), 1, "{:?}", notifier.sent());
        assert!(
            said[0].starts_with("\u{2139}\u{fe0f} *ETH* LONG")
                && said[0].contains("(`0.25` mot `0.1`)"),
            "{said:?}"
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_bigger_position_leaves_the_guard_to_tighten_the_stop() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("bigger-guard");
        std::env::set_var("STATE_DIR", &dir);
        let ex = Fake::default();
        // A short 10 % in profit with its stop at 2100; the bot opened 1.
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("ETHUSDC", -2.0, 1_800.0));
        ex.triggers.lock().unwrap().push(TriggerOrder {
            quantity: 2.0,
            ..stop_at(7, 2_100.0)
        });
        std::env::set_var("WATCH_BE_PCT", "3");
        std::env::set_var("WATCH_KEEP_FROM_PCT", "6");
        std::env::set_var("WATCH_KEEP_PCT", "50");
        let params = StrategyParams {
            trailing_stop_atr: 2.0,
            ..quiet_params()
        };
        let mut owned = Owned::default();
        owned.mark("ETHUSDC", true, 1.0).unwrap();
        let notifier = quiet();
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        for _ in 0..2 {
            run_cycle(
                &ex,
                &test_config(),
                20,
                &mut risk,
                &notifier,
                &params,
                no_wallet(),
                &mut owned,
            )
            .await
            .unwrap();
        }
        std::env::remove_var("WATCH_BE_PCT");
        std::env::remove_var("WATCH_KEEP_FROM_PCT");
        std::env::remove_var("WATCH_KEEP_PCT");
        std::env::remove_var("STATE_DIR");
        // Only the guard wrote: it moved the stop as it does for the
        // owner's own (the loop's cancel of leftovers would be a third call).
        let log = ex.log();
        assert_eq!(log, vec!["cancel 7", "trigger Stop BUY 1900"], "{log:?}");
        assert_eq!(
            ex.triggers
                .lock()
                .unwrap()
                .iter()
                .map(|o| o.trigger_price)
                .collect::<Vec<_>>(),
            vec![1_900.0],
            "{log:?}"
        );
        assert!(!owned.has("ETHUSDC"));
        let said = notifier
            .sent()
            .iter()
            .filter(|m| m.contains("st\u{f8}rre enn det botten"))
            .count();
        assert_eq!(said, 1, "{:?}", notifier.sent());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_smaller_position_after_the_lock_is_still_the_bots_own() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("smaller");
        std::env::set_var("STATE_DIR", &dir);
        // The lock sold half of what the bot opened.
        let (ex, config, mut owned) = sized_setup(0.1, 0.2);
        let notifier = quiet();
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &notifier,
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        std::env::remove_var("STATE_DIR");
        assert!(owned.has("ETHUSDC"), "the record stays");
        assert!(
            ex.log().iter().any(|c| c.starts_with("trigger Stop SELL")),
            "managed as the bot's own: {:?}",
            ex.log()
        );
        assert!(
            !notifier
                .sent()
                .iter()
                .any(|m| m.contains("st\u{f8}rre enn")),
            "{:?}",
            notifier.sent()
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_guard_tightens_the_owners_stop_and_leaves_the_bots_own() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("hybrid-guard");
        std::env::set_var("STATE_DIR", &dir);
        let ex = Fake::default();
        // Two shorts 10 % in profit, each with its stop at 2100: ETH is the
        // bot's, BTC the owner's.
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("ETHUSDC", -1.0, 1_800.0));
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("BTCUSDC", -1.0, 1_800.0));
        ex.triggers.lock().unwrap().extend([
            TriggerOrder {
                quantity: 1.0,
                ..stop_at(7, 2_100.0)
            },
            TriggerOrder {
                quantity: 1.0,
                ..stop_at(8, 2_100.0)
            },
        ]);
        *ex.symbol_of.lock().unwrap() = [(7, "ETHUSDC".to_string()), (8, "BTCUSDC".to_string())]
            .into_iter()
            .collect();
        std::env::set_var("WATCH_BE_PCT", "3");
        std::env::set_var("WATCH_KEEP_FROM_PCT", "6");
        std::env::set_var("WATCH_KEEP_PCT", "50");
        let mut config = test_config();
        config.trading_pairs = vec!["ETHUSDC".into(), "BTCUSDC".into()];
        let params = StrategyParams {
            trailing_stop_atr: 2.0,
            ..quiet_params()
        };
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        let mut owned = owned_eth();
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &params,
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        std::env::remove_var("WATCH_BE_PCT");
        std::env::remove_var("WATCH_KEEP_FROM_PCT");
        std::env::remove_var("WATCH_KEEP_PCT");
        std::env::remove_var("STATE_DIR");
        let by = ex.symbol_of.lock().unwrap().clone();
        let stop_of = |symbol: &str| {
            ex.triggers
                .lock()
                .unwrap()
                .iter()
                .filter(|o| by.get(&o.id).is_some_and(|s| s == symbol))
                .map(|o| o.trigger_price)
                .collect::<Vec<_>>()
        };
        assert_eq!(stop_of("BTCUSDC"), vec![1_900.0], "{:?}", ex.log());
        assert_eq!(stop_of("ETHUSDC"), vec![2_100.0], "{:?}", ex.log());
        assert!(!ex.log().iter().any(|c| c == "cancel 7"), "{:?}", ex.log());
        assert!(!ex.log().iter().any(|c| c.starts_with("market")));
        assert!(owned.has("ETHUSDC") && !owned.has("BTCUSDC"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_pyramid_skips_the_bots_own_positions() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("pyramid-skip");
        std::env::set_var("STATE_DIR", &dir);
        std::env::set_var("WATCH_PYRAMID_STEP_PCT", "5");
        std::env::set_var("WATCH_PYRAMID_MAX", "3");
        let ex = Fake::default();
        ex.positions.lock().unwrap().push(FuturesPosition {
            liquidation_price: 3_000.0,
            ..foreign_position("ETHUSDC", -0.1, 1_880.0)
        });
        ex.triggers.lock().unwrap().push(TriggerOrder {
            quantity: 0.1,
            ..stop_at(9, 2_100.0)
        });
        *ex.account_after.lock().unwrap() = Some(FuturesAccount {
            equity: 120.0,
            available: 100.0,
        });
        let skip = BTreeSet::from(["ETHUSDC".to_string()]);
        pyramid(&ex, &quiet(), &skip).await.unwrap();
        assert!(ex.log().is_empty(), "{:?}", ex.log());
        // The same position, not skipped, is added to.
        pyramid(&ex, &quiet(), &BTreeSet::new()).await.unwrap();
        std::env::remove_var("WATCH_PYRAMID_STEP_PCT");
        std::env::remove_var("WATCH_PYRAMID_MAX");
        std::env::remove_var("STATE_DIR");
        assert!(ex.log().iter().any(|c| c.starts_with("market SELL")));
    }

    #[test]
    fn a_quiet_pair_gets_no_sl_tp_new_or_closed_message_but_keeps_the_rest() {
        let pos = foreign_position("BTCUSDC", -0.25, 47_372.0);
        let book = |stop: f64, target: f64| {
            vec![(
                "BTCUSDC".to_string(),
                vec![
                    TriggerOrder {
                        quantity: 0.25,
                        ..stop_at(1, stop)
                    },
                    order(2, Some(TriggerKind::TakeProfit), Side::Buy, target),
                ],
            )]
        };
        let none = BTreeSet::new();
        let hush = BTreeSet::from(["BTCUSDC".to_string()]);
        for (quiet_set, is_quiet) in [(&hush, true), (&none, false)] {
            let mut clock = StatusClock {
                hourly: 0,
                seen: Default::default(),
                warned: Vec::new(),
                started: false,
            };
            let t0 = 10 * HOUR_MS;
            let first = book(49_400.0, 45_000.0);
            status_with(
                &mut clock,
                t0,
                std::slice::from_ref(&pos),
                &first,
                quiet_set,
            );
            let second = book(48_500.0, 44_000.0);
            let out = status_with(
                &mut clock,
                t0 + 600_000,
                std::slice::from_ref(&pos),
                &second,
                quiet_set,
            );
            let sl_tp = out
                .iter()
                .filter(|m| m.contains(" SL ") || m.contains(" TP "))
                .count();
            assert_eq!(sl_tp, if is_quiet { 0 } else { 2 }, "{out:?}");
            // A move of 1 % is still news for a quiet pair.
            let moved = FuturesPosition {
                mark_price: 47_372.0 * 0.98,
                ..pos.clone()
            };
            let out = status_with(
                &mut clock,
                t0 + 700_000,
                std::slice::from_ref(&moved),
                &second,
                quiet_set,
            );
            assert!(out.iter().any(|m| m.contains("i din favør")), "{out:?}");
            // So is a position close to its liquidation.
            let near = FuturesPosition {
                liquidation_price: 47_400.0,
                ..pos.clone()
            };
            let out = status_with(
                &mut clock,
                t0 + 800_000,
                std::slice::from_ref(&near),
                &second,
                quiet_set,
            );
            assert!(
                out.iter().any(|m| m.contains("Nær SL eller likvidasjon")),
                "{out:?}"
            );
            // The bot announces its own exits and entries; the owner's are
            // announced here.
            let closed = status_with(&mut clock, t0 + 1_200_000, &[], &second, quiet_set);
            assert_eq!(
                closed.iter().any(|m| m.contains("lukket")),
                !is_quiet,
                "{closed:?}"
            );
            let opened = status_with(
                &mut clock,
                t0 + 1_800_000,
                std::slice::from_ref(&pos),
                &second,
                quiet_set,
            );
            assert_eq!(
                opened.iter().any(|m| m.contains("Ny posisjon")),
                !is_quiet,
                "{opened:?}"
            );
        }
    }

    // ----- leverage, orders and the record: what the owner keeps -----

    fn pairs(config: &mut Config, list: &[&str]) {
        config.trading_pairs = list.iter().map(|s| s.to_string()).collect();
    }

    /// A fresh status clock for the shared one.
    fn reset_status() {
        *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = StatusClock {
            hourly: 0,
            seen: Default::default(),
            warned: Vec::new(),
            started: false,
        };
    }

    /// A breakout long is on offer for ETHUSDC and an entry can go through.
    fn entry_fake() -> Fake {
        Fake {
            candles: Some(breakout_candles()),
            fill_price: 1_500.0,
            ..Default::default()
        }
    }

    fn breakout_config() -> Config {
        let mut config = test_config();
        config.strategy = StrategyKind::Breakout;
        config
    }

    fn count(ex: &Fake, what: &str) -> usize {
        ex.log().iter().filter(|c| c.starts_with(what)).count()
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn startup_makes_no_leverage_call_on_any_pair() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("WATCH_ONLY");
        let ex = Fake::default();
        {
            let mut held = ex.positions.lock().unwrap();
            held.push(foreign_position("ETHUSDC", 0.5, 2_000.0)); // the owner's
            held.push(foreign_position("BTCUSDC", -0.1, 2_000.0)); // the bot's
        }
        // SOLUSDC is flat, maybe with only resting orders of the owner's.
        let mut config = test_config();
        pairs(&mut config, &["ETHUSDC", "BTCUSDC", "SOLUSDC"]);
        let settings = FuturesSettings {
            base_url: String::new(),
            leverage: 3,
        };
        startup(&ex, &config, &settings).await.unwrap();
        let log = ex.log();
        assert!(
            !log.iter().any(|c| c.starts_with("leverage")),
            "startup must not change leverage: {log:?}"
        );
        assert_eq!(count(&ex, "klines"), 3, "the rest of startup still runs");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_entry_sets_the_bots_leverage_before_the_order() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("entry-leverage");
        std::env::set_var("STATE_DIR", &dir);
        let ex = entry_fake();
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
        let mut owned = Owned::default();
        run_cycle(
            &ex,
            &breakout_config(),
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        std::env::remove_var("STATE_DIR");
        let log = ex.log();
        let lev = log.iter().position(|c| c == "leverage ETHUSDC 20");
        let market = log.iter().position(|c| c.starts_with("market BUY"));
        assert!(lev.is_some() && market.is_some(), "{log:?}");
        assert!(lev < market, "leverage first: {log:?}");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_record_is_on_disk_when_the_market_order_goes_out() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("entry-order");
        std::env::set_var("STATE_DIR", &dir);
        let file = dir.join(OWNED_FILE);
        let ex = Fake {
            probe: Some(file.clone()),
            ..entry_fake()
        };
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
        let mut owned = Owned::load(file);
        run_cycle(
            &ex,
            &breakout_config(),
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        std::env::remove_var("STATE_DIR");
        let log = ex.log();
        let seen = log.iter().position(|c| c.starts_with("record"));
        assert!(seen.is_some(), "an entry went out: {log:?}");
        let order = &log[seen.unwrap() + 1];
        assert!(order.starts_with("market BUY"), "{log:?}");
        // The record holds the quantity of the order that follows it.
        let qty = order.split(' ').nth(2).unwrap();
        assert_eq!(
            log[seen.unwrap()],
            format!("record Some(\"ETHUSDC LONG {qty}\\n\")"),
            "{log:?}"
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_flat_pair_with_a_record_loses_only_the_bots_close_orders() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ex = Fake::default();
        ex.triggers.lock().unwrap().extend([
            stop_at(7, 2_100.0),                                         // the bot's stop
            order(8, Some(TriggerKind::TakeProfit), Side::Buy, 1_800.0), // its target
            TriggerOrder {
                quantity: 0.5,
                ..stop_at(9, 2_200.0) // a conditional order with a size
            },
            order(10, Some(TriggerKind::Stop), Side::Sell, 1_900.0), // the other side
        ]);
        let mut owned = owned_eth(); // SHORT: closes with buys
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        run_cycle(
            &ex,
            &test_config(),
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        assert_eq!(count(&ex, "cancel"), 2, "{:?}", ex.log());
        assert!(!ex.log().iter().any(|c| c == "cancel_all"));
        let left: Vec<u64> = ex.triggers.lock().unwrap().iter().map(|o| o.id).collect();
        assert_eq!(left, vec![9, 10]);
        assert!(!owned.has("ETHUSDC"));

        // A refused cancel keeps the record, so the next cycle tries again.
        let ex = Fake {
            cancel_fails: true,
            ..Fake::default()
        };
        ex.triggers.lock().unwrap().push(stop_at(7, 2_100.0));
        let mut owned = owned_eth();
        run_cycle(
            &ex,
            &test_config(),
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        assert!(owned.has("ETHUSDC"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_stale_record_cancels_only_the_leftovers_of_its_own_side() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let owners_long = || {
            let ex = Fake::default();
            ex.positions
                .lock()
                .unwrap()
                .push(foreign_position("ETHUSDC", 0.5, 2_000.0));
            ex.triggers.lock().unwrap().extend([
                order(7, Some(TriggerKind::Stop), Side::Sell, 1_900.0), // his stop
                order(8, Some(TriggerKind::Stop), Side::Buy, 2_100.0),  // a gone short's
            ]);
            ex
        };
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        let ex = owners_long();
        let mut owned = owned_eth(); // SHORT; the position is the owner's LONG
        run_cycle(
            &ex,
            &test_config(),
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        assert_eq!(count(&ex, "cancel"), 1, "{:?}", ex.log());
        assert!(ex.log().iter().any(|c| c == "cancel 8"));
        assert!(!owned.has("ETHUSDC"));
        assert_eq!(ex.positions.lock().unwrap().len(), 1);

        // When the cancel fails the record stays for the next cycle.
        let ex = Fake {
            cancel_fails: true,
            ..owners_long()
        };
        let mut owned = owned_eth();
        run_cycle(
            &ex,
            &test_config(),
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        assert!(owned.has("ETHUSDC"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_signal_exit_leaves_foreign_orders_alone_and_force_close_cancels_all() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let short = position(-0.02);
        let ex = Fake::default();
        ex.triggers.lock().unwrap().extend([
            stop_at(7, 2_100.0),
            TriggerOrder {
                quantity: 0.5,
                ..stop_at(8, 2_200.0)
            },
            order(9, Some(TriggerKind::Stop), Side::Sell, 1_900.0),
        ]);
        close_position(&ex, &short, "signal exit", false, &quiet())
            .await
            .unwrap();
        assert_eq!(ex.log(), vec!["market BUY 0.02 reduce", "cancel 7"]);
        let left: Vec<u64> = ex.triggers.lock().unwrap().iter().map(|o| o.id).collect();
        assert_eq!(left, vec![8, 9]);

        // The owner's emergency switch clears the pair.
        let ex = Fake::default();
        ex.positions.lock().unwrap().push(short);
        std::env::set_var("FORCE_CLOSE", "true");
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        let result = run_cycle(
            &ex,
            &test_config(),
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut Owned::default(),
        )
        .await;
        std::env::remove_var("FORCE_CLOSE");
        result.unwrap();
        assert_eq!(ex.log(), vec!["market BUY 0.02 reduce", "cancel_all"]);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_refused_entry_drops_its_record_only_when_the_pair_is_flat() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("refused-entry");
        std::env::set_var("STATE_DIR", &dir);
        let file = dir.join(OWNED_FILE);
        let config = breakout_config();
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);

        // The stop is refused, the entry undone: flat, so no record is left.
        let ex = Fake {
            stop_rejects: true,
            ..entry_fake()
        };
        let mut owned = Owned::load(file.clone());
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        assert!(count(&ex, "market BUY") == 1, "{:?}", ex.log());
        assert!(!owned.has("ETHUSDC"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
        assert!(!ex.log().iter().any(|c| c == "cancel_all"));

        // The position is still there (the undo failed): the record stays.
        let ex = Fake {
            stop_rejects: true,
            ..entry_fake()
        };
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("ETHUSDC", 0.1, 1_500.0));
        let mut owned = Owned::default();
        let result = manage_symbol(
            &ex,
            &config,
            20,
            "ETHUSDC",
            None,
            true,
            true,
            &quiet(),
            &quiet_params(),
            &mut owned,
        )
        .await;
        std::env::remove_var("STATE_DIR");
        assert!(result.is_err());
        assert!(owned.has("ETHUSDC"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn no_entry_without_a_record_on_disk_and_one_alert_only() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("unwritable");
        std::env::set_var("STATE_DIR", &dir);
        OWNED_UNSAVED_ALERTED.store(false, Ordering::SeqCst);
        let ex = entry_fake();
        let notifier = quiet();
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
        let mut owned = Owned::load(dir.join("missing-dir").join(OWNED_FILE));
        for _ in 0..2 {
            run_cycle(
                &ex,
                &breakout_config(),
                20,
                &mut risk,
                &notifier,
                &quiet_params(),
                no_wallet(),
                &mut owned,
            )
            .await
            .unwrap();
        }
        std::env::remove_var("STATE_DIR");
        assert_eq!(count(&ex, "market"), 0, "no order: {:?}", ex.log());
        assert_eq!(count(&ex, "trigger"), 0);
        assert!(!owned.has("ETHUSDC"), "the mark is taken back");
        let alerts: Vec<String> = notifier
            .sent()
            .into_iter()
            .filter(|m| m.contains("Ownership record not saved"))
            .collect();
        assert_eq!(alerts.len(), 1, "{:?}", notifier.sent());
        assert!(alerts[0].contains("No new entries"), "{alerts:?}");
        OWNED_UNSAVED_ALERTED.store(false, Ordering::SeqCst);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_record_that_cannot_be_cleared_alerts_but_is_forgotten() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        OWNED_UNSAVED_ALERTED.store(false, Ordering::SeqCst);
        let dir = state_dir("unclearable");
        let mut owned = Owned::load(dir.join("missing-dir").join(OWNED_FILE));
        owned.set.insert("ETHUSDC".to_string(), (true, 1.0));
        let notifier = quiet();
        let ex = Fake::default();
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
        run_cycle(
            &ex,
            &test_config(),
            20,
            &mut risk,
            &notifier,
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        assert!(!owned.has("ETHUSDC"));
        let alerts = notifier
            .sent()
            .iter()
            .filter(|m| m.contains("Ownership record not saved"))
            .count();
        assert_eq!(alerts, 1, "{:?}", notifier.sent());
        OWNED_UNSAVED_ALERTED.store(false, Ordering::SeqCst);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_unreadable_record_is_reported_once() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        OWNED_UNSAVED_ALERTED.store(false, Ordering::SeqCst);
        OWNED_UNREAD_ALERTED.store(false, Ordering::SeqCst);
        let dir = state_dir("unreadable");
        // A directory where the file should be: a read error, not NotFound.
        let mut owned = Owned::load(dir.clone());
        let e = owned.take_read_error().expect("a read error");
        assert!(e.contains(&dir.display().to_string()), "{e}");
        assert!(owned.take_read_error().is_none());
        assert!(owned.symbols().is_empty());
        assert!(Owned::load(dir.join("nothing")).take_read_error().is_none());
        let notifier = quiet();
        ownership_alert(&notifier, &OWNED_UNREAD_ALERTED, "first").await;
        ownership_alert(&notifier, &OWNED_UNREAD_ALERTED, "second").await;
        // "Not read" does not silence a later "not saved".
        ownership_alert(&notifier, &OWNED_UNSAVED_ALERTED, "third").await;
        assert_eq!(
            notifier.sent(),
            vec!["first".to_string(), "third".to_string()]
        );
        OWNED_UNREAD_ALERTED.store(false, Ordering::SeqCst);
        OWNED_UNSAVED_ALERTED.store(false, Ordering::SeqCst);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_cycle_gives_the_bots_own_position_no_pyramid_add() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("pyramid-cycle");
        std::env::set_var("STATE_DIR", &dir);
        std::env::set_var("WATCH_PYRAMID_STEP_PCT", "5");
        std::env::set_var("WATCH_PYRAMID_MAX", "3");
        let setup = || {
            let ex = Fake::default();
            ex.positions.lock().unwrap().push(FuturesPosition {
                liquidation_price: 3_000.0,
                ..foreign_position("ETHUSDC", -0.1, 1_880.0)
            });
            ex.triggers.lock().unwrap().push(TriggerOrder {
                quantity: 0.1,
                ..stop_at(9, 2_100.0)
            });
            *ex.account_after.lock().unwrap() = Some(FuturesAccount {
                equity: 120.0,
                available: 100.0,
            });
            ex
        };
        let cycle = |ex: Fake, owned: Owned| async move {
            let mut owned = owned;
            let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);
            run_cycle(
                &ex,
                &test_config(),
                20,
                &mut risk,
                &quiet(),
                &quiet_params(),
                no_wallet(),
                &mut owned,
            )
            .await
            .unwrap();
            ex.log()
        };
        // The bot's own short: managed, never added to.
        let log = cycle(setup(), owned_eth()).await;
        assert!(!log.iter().any(|c| c.starts_with("market")), "{log:?}");
        // The same position as the owner's gets its add.
        let log = cycle(setup(), Owned::default()).await;
        std::env::remove_var("WATCH_PYRAMID_STEP_PCT");
        std::env::remove_var("WATCH_PYRAMID_MAX");
        std::env::remove_var("STATE_DIR");
        assert!(log.iter().any(|c| c.starts_with("market SELL")), "{log:?}");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_owner_hears_of_a_stop_out_but_not_twice_of_a_signal_exit() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("status-quiet");
        std::env::set_var("STATE_DIR", &dir);
        let config = breakout_config();
        let held = || {
            let ex = Fake::default();
            ex.positions
                .lock()
                .unwrap()
                .push(foreign_position("ETHUSDC", -0.1, 2_000.0));
            ex.triggers.lock().unwrap().push(TriggerOrder {
                quantity: 0.1,
                ..stop_at(9, 2_100.0)
            });
            ex
        };
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.02);

        // Stop-out: the exchange closed it; the flat branch clears the record
        // first, so the status counts it as closed and says so.
        reset_status();
        let mut owned = owned_eth();
        run_cycle(
            &held(),
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        let notifier = quiet();
        run_cycle(
            &Fake::default(),
            &config,
            20,
            &mut risk,
            &notifier,
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        let sent = notifier.sent().join("\n");
        assert!(sent.contains("lukket"), "{sent}");

        // Signal exit: the record is still there when the status runs, so
        // only the bot's own message goes out. Rising candles cover a short.
        reset_status();
        let mut owned = owned_eth();
        run_cycle(
            &held(),
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        let notifier = quiet();
        let ex = Fake {
            candles: Some(breakout_candles()),
            closes_on_reduce: true,
            fill_price: 2_000.0,
            ..held()
        };
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &notifier,
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        std::env::remove_var("STATE_DIR");
        let sent = notifier.sent().join("\n");
        assert!(ex.log().iter().any(|c| c.starts_with("market BUY")));
        assert!(sent.contains("closed (signal exit)"), "{sent}");
        assert!(!sent.contains("lukket"), "{sent}");
        reset_status();
    }

    // ----- the entry is planned from the live price -----

    /// What the planned stop distance is for `entry_fake`'s candles.
    fn planned_distance() -> (f64, f64) {
        let candles = breakout_candles();
        let close = candles.last().unwrap().close;
        let atr = strategy::compute_indicators(&candles, &candles, close)
            .unwrap()
            .atr_14;
        (close, 1.5 * atr)
    }

    /// One cycle on a flat ETHUSDC; the live price served as `ex` says.
    async fn live_cycle(ex: &Fake, config: &Config, params: &StrategyParams) -> Owned {
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
        let mut owned = Owned::load(crate::risk::state_dir_from_env().join(OWNED_FILE));
        run_cycle(
            ex,
            config,
            20,
            &mut risk,
            &quiet(),
            params,
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        owned
    }

    /// The price of the first logged call starting with `what`.
    fn logged_price(ex: &Fake, what: &str) -> f64 {
        let log = ex.log();
        let line = log.iter().find(|c| c.starts_with(what)).unwrap();
        line.rsplit(' ').next().unwrap().parse().unwrap()
    }

    fn nothing_placed_or_recorded(ex: &Fake, dir: &std::path::Path, what: &str) {
        let log = ex.log();
        assert!(
            !log.iter().any(|c| c.starts_with("market")
                || c.starts_with("trigger")
                || c.starts_with("cancel")
                || c.starts_with("leverage")),
            "{what}: {log:?}"
        );
        assert!(!dir.join(OWNED_FILE).exists(), "{what}: ownership record");
        assert!(!dir.join(OWN_PYRAMID_FILE).exists(), "{what}: scaling line");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_entry_keeps_its_stop_distance_from_the_live_price() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (close, distance) = planned_distance();
        // A high risk so the margin cap (which depends on the price) binds.
        let mut config = breakout_config();
        config.risk_per_trade = 1.0;
        let dir = state_dir("live-entry");
        let _vars = OwnEnv::new(&dir, &[]);
        let mut quantities = Vec::new();
        for (name, drift) in [("above", 0.8 * distance), ("below", -0.8 * distance)] {
            let live = close + drift;
            let ex = Fake {
                live_price: Some(live),
                ..entry_fake()
            };
            live_cycle(&ex, &config, &quiet_params()).await;
            assert_eq!(count(&ex, "klines1m"), 1, "{name}: {:?}", ex.log());
            let stop = logged_price(&ex, "trigger Stop SELL");
            assert!((stop - (live - distance)).abs() <= 0.011, "{name}: {stop}");
            // Sized as plan_entry sizes it at the live price.
            let account = ex.account().await.unwrap();
            let plan = plan_entry(
                false,
                live,
                live - distance,
                account.equity,
                account.available,
                config.risk_per_trade,
                20,
                config.max_open_positions,
                &eth("ETHUSDC"),
            )
            .unwrap();
            let qty = logged_price(&ex, "market BUY");
            assert_eq!(qty, plan.quantity, "{name}");
            quantities.push(qty);
            std::fs::remove_file(dir.join(OWNED_FILE)).unwrap();
        }
        assert!(quantities[0] < quantities[1], "{quantities:?}");
        // Unchanged price: the stop is where it always was.
        let ex = entry_fake();
        live_cycle(&ex, &config, &quiet_params()).await;
        let stop = logged_price(&ex, "trigger Stop SELL");
        assert!((stop - (close - distance)).abs() <= 0.011, "{stop}");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_short_entry_keeps_its_stop_distance_from_the_live_price() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("live-short");
        let _vars = OwnEnv::new(&dir, &[]);
        let candles = falling_candles();
        let close = candles.last().unwrap().close;
        let atr = strategy::compute_indicators(&candles, &candles, close)
            .unwrap()
            .atr_14;
        let distance = 1.5 * atr;
        let live = close + 0.5 * distance;
        let ex = Fake {
            candles: Some(candles),
            fill_price: close,
            live_price: Some(live),
            ..Default::default()
        };
        live_cycle(&ex, &breakout_config(), &quiet_params()).await;
        assert!(!markets(&ex).is_empty(), "{:?}", ex.log());
        assert!(markets(&ex)[0].starts_with("market SELL"), "{:?}", ex.log());
        let stop = logged_price(&ex, "trigger Stop BUY");
        assert!((stop - (live + distance)).abs() <= 0.011, "{stop}");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_price_that_ran_a_full_stop_distance_places_nothing() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (close, distance) = planned_distance();
        for (name, live) in [
            ("up exactly", close + distance),
            ("down exactly", close - distance),
            ("up through", close + 3.0 * distance),
            ("down through", close - 3.0 * distance),
        ] {
            let dir = state_dir("live-drift");
            let _vars = OwnEnv::new(&dir, &[]);
            let ex = Fake {
                live_price: Some(live),
                ..entry_fake()
            };
            let owned = live_cycle(&ex, &breakout_config(), &quiet_params()).await;
            nothing_placed_or_recorded(&ex, &dir, name);
            assert!(!owned.has("ETHUSDC"), "{name}");
            assert_eq!(count(&ex, "klines1m"), 1, "{name}: asked once");
        }
        // Just inside the distance it still enters.
        let dir = state_dir("live-inside");
        let _vars = OwnEnv::new(&dir, &[]);
        let ex = Fake {
            live_price: Some(close + 0.99 * distance),
            ..entry_fake()
        };
        live_cycle(&ex, &breakout_config(), &quiet_params()).await;
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn no_live_price_no_entry() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (name, fake) in [
            (
                "error",
                Fake {
                    live_error: Some("timeout".into()),
                    ..entry_fake()
                },
            ),
            (
                "empty",
                Fake {
                    live_empty: true,
                    ..entry_fake()
                },
            ),
            (
                "zero",
                Fake {
                    live_price: Some(0.0),
                    ..entry_fake()
                },
            ),
            (
                "not a number",
                Fake {
                    live_price: Some(f64::NAN),
                    ..entry_fake()
                },
            ),
        ] {
            let dir = state_dir("live-none");
            let _vars = OwnEnv::new(&dir, &[]);
            live_cycle(&fake, &breakout_config(), &quiet_params()).await;
            nothing_placed_or_recorded(&fake, &dir, name);
            assert_eq!(count(&fake, "klines1m"), 1, "{name}");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_one_hour_gate_blocks_before_the_live_price_is_asked() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("live-gate");
        let _vars = OwnEnv::new(&dir, &[]);
        // Rising 1h candles: RSI far above 75, so the long is held back.
        let params = StrategyParams {
            entry_rsi_1h: 25.0,
            ..quiet_params()
        };
        let ex = Fake {
            live_error: Some("must not be asked".into()),
            ..entry_fake()
        };
        live_cycle(&ex, &breakout_config(), &params).await;
        assert_eq!(count(&ex, "klines1m"), 0, "{:?}", ex.log());
        nothing_placed_or_recorded(&ex, &dir, "gate");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_stale_one_minute_candle_is_no_live_price() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("live-stale");
        let _vars = OwnEnv::new(&dir, &[]);
        let ex = Fake {
            live_age_ms: Some(240_000),
            ..entry_fake()
        };
        live_cycle(&ex, &breakout_config(), &quiet_params()).await;
        nothing_placed_or_recorded(&ex, &dir, "4 minutes old");
        assert_eq!(count(&ex, "klines1m"), 1);
        // A current one enters; so does one a little over the edge's inside.
        for age in [0, 170_000] {
            let dir = state_dir("live-current");
            std::env::set_var("STATE_DIR", &dir);
            let ex = Fake {
                live_age_ms: Some(age),
                ..entry_fake()
            };
            live_cycle(&ex, &breakout_config(), &quiet_params()).await;
            assert_eq!(markets(&ex).len(), 1, "{age}: {:?}", ex.log());
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_rate_limited_live_price_call_reaches_the_back_off() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("live-limited");
        let _vars = OwnEnv::new(&dir, &[]);
        let ex = Fake {
            live_error: Some("Binance API error -1003: Too many requests".into()),
            ..entry_fake()
        };
        let err = manage_symbol(
            &ex,
            &breakout_config(),
            20,
            "ETHUSDC",
            None,
            true,
            true,
            &quiet(),
            &quiet_params(),
            &mut Owned::default(),
        )
        .await
        .unwrap_err();
        assert!(is_rate_limited(&err), "{err}");
        nothing_placed_or_recorded(&ex, &dir, "rate limited");
    }

    // ----- one look per closed signal candle (entry-candles.txt) -----

    fn entry_fake_closing_at(last_close: u64) -> Fake {
        Fake {
            candles: Some(breakout_candles_closing_at(last_close)),
            ..entry_fake()
        }
    }

    fn used_candle(dir: &std::path::Path) -> Option<u64> {
        entry_candles_load(&dir.join(ENTRY_CANDLES_FILE))
            .get("ETHUSDC")
            .copied()
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_entry_needs_a_candle_inside_the_window() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_ms();
        let dir = state_dir("fresh-old");
        let _vars = OwnEnv::new(&dir, &[]);
        let old = entry_fake_closing_at(now - ENTRY_FRESH_MS - 60_000);
        live_cycle(&old, &breakout_config(), &quiet_params()).await;
        nothing_placed_or_recorded(&old, &dir, "stale");
        assert!(!dir.join(ENTRY_CANDLES_FILE).exists());
        assert_eq!(count(&old, "klines1m"), 0, "stopped before the live price");
        let inside = entry_fake_closing_at(now - ENTRY_FRESH_MS + 120_000);
        live_cycle(&inside, &breakout_config(), &quiet_params()).await;
        assert_eq!(markets(&inside).len(), 1, "{:?}", inside.log());
        assert_eq!(used_candle(&dir), Some(now - ENTRY_FRESH_MS + 120_000));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_entry_window_is_thirty_minutes() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let min = 60_000;
        for (name, minutes_ago, enters) in [("fresh-29", 29, true), ("fresh-31", 31, false)] {
            let dir = state_dir(name);
            let _vars = OwnEnv::new(&dir, &[]);
            let ex = entry_fake_closing_at(now_ms() - minutes_ago * min);
            live_cycle(&ex, &breakout_config(), &quiet_params()).await;
            assert_eq!(markets(&ex).len(), usize::from(enters), "{name}");
        }
    }

    #[test]
    fn a_used_candle_never_goes_back() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("fresh-monotone");
        let _vars = OwnEnv::new(&dir, &[]);
        let file = dir.join(ENTRY_CANDLES_FILE);
        std::fs::write(&file, "BTCUSDC 50\nETHUSDC 1000\n").unwrap();
        for (close, want) in [(999, 1000), (1000, 1000), (1001, 1001)] {
            entry_candle_use("ETHUSDC", close).unwrap();
            let map = entry_candles_load(&file);
            assert_eq!(map["ETHUSDC"], want, "{close}");
            assert_eq!(map["BTCUSDC"], 50, "other pairs survive");
        }
        // A pair without a line gets one.
        entry_candle_use("SOLUSDC", 7).unwrap();
        assert_eq!(entry_candles_load(&file).len(), 3);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_refused_or_undone_entry_still_uses_the_candle_up() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let t = now_ms() - 120_000;
        for (name, refused) in [("fresh-refused", true), ("fresh-undone", false)] {
            let dir = state_dir(name);
            let _vars = OwnEnv::new(&dir, &[]);
            let mut ex = entry_fake_closing_at(t);
            if refused {
                ex.market_error = Some("order rejected".into());
            } else {
                ex.stop_rejects = true;
                ex.closes_on_reduce = true;
            }
            let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
            let mut owned = Owned::load(dir.join(OWNED_FILE));
            let _ = run_cycle(
                &ex,
                &breakout_config(),
                20,
                &mut risk,
                &quiet(),
                &quiet_params(),
                no_wallet(),
                &mut owned,
            )
            .await;
            let first: Vec<String> = markets(&ex);
            assert!(!first.is_empty(), "{name}: tried once: {:?}", ex.log());
            assert!(!owned.has("ETHUSDC"), "{name}: record cleared");
            assert!(!Owned::load(dir.join(OWNED_FILE)).has("ETHUSDC"), "{name}");
            assert_eq!(used_candle(&dir), Some(t), "{name}: candle used up");
            // The next cycle on the same candle sends nothing.
            let again = entry_fake_closing_at(t);
            live_cycle(&again, &breakout_config(), &quiet_params()).await;
            assert!(markets(&again).is_empty(), "{name}: {:?}", again.log());
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_candle_is_used_once_even_after_a_stop_out_and_a_restart() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("fresh-once");
        let _vars = OwnEnv::new(&dir, &[]);
        let t = now_ms() - 120_000;
        let first = entry_fake_closing_at(t);
        live_cycle(&first, &breakout_config(), &quiet_params()).await;
        assert_eq!(markets(&first).len(), 1, "{:?}", first.log());
        assert_eq!(used_candle(&dir), Some(t));
        // The position is gone (stopped out): later cycles, each with fresh
        // state loaded from disk as after a restart, see the same candle.
        for _ in 0..3 {
            let again = entry_fake_closing_at(t);
            live_cycle(&again, &breakout_config(), &quiet_params()).await;
            nothing_placed_or_recorded_except_record(&again);
        }
        assert_eq!(used_candle(&dir), Some(t));
        // The next candle closes with a signal: one more entry.
        let next = entry_fake_closing_at(t + 60_000);
        live_cycle(&next, &breakout_config(), &quiet_params()).await;
        assert_eq!(markets(&next).len(), 1, "{:?}", next.log());
        assert_eq!(used_candle(&dir), Some(t + 60_000));
    }

    fn nothing_placed_or_recorded_except_record(ex: &Fake) {
        let log = ex.log();
        assert!(
            !log.iter().any(|c| c.starts_with("market")
                || c.starts_with("trigger")
                || c.starts_with("leverage")),
            "{log:?}"
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn holding_the_bots_position_uses_the_candle_up() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("fresh-held");
        let _vars = OwnEnv::new(&dir, &[]);
        let t = now_ms() - 120_000;
        let (mut ex, mut owned) = own_setup(false, 2_000.0, &dir);
        ex.candles = Some(breakout_candles_closing_at(t));
        own_pass(&ex, &mut owned, &quiet(), 2_000.0, true)
            .await
            .unwrap();
        assert_eq!(used_candle(&dir), Some(t));
        let written = std::fs::read_to_string(dir.join(ENTRY_CANDLES_FILE)).unwrap();
        assert_eq!(written, format!("ETHUSDC {t}\n"));
        // Gone again: the same candle gives nothing, the next one does.
        let same = entry_fake_closing_at(t);
        live_cycle(&same, &breakout_config(), &quiet_params()).await;
        assert!(markets(&same).is_empty(), "{:?}", same.log());
        let next = entry_fake_closing_at(t + 60_000);
        live_cycle(&next, &breakout_config(), &quiet_params()).await;
        assert_eq!(markets(&next).len(), 1, "{:?}", next.log());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_owners_position_does_not_use_a_candle() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("fresh-owner");
        let _vars = OwnEnv::new(&dir, &[]);
        // Through a whole cycle: no record, so the position is the owner's.
        let ex = entry_fake();
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("ETHUSDC", 0.5, 2_000.0));
        live_cycle(&ex, &breakout_config(), &quiet_params()).await;
        assert!(!dir.join(ENTRY_CANDLES_FILE).exists());
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        // And straight into manage_symbol, which is the bot's path only.
        let pos = foreign_position("ETHUSDC", 0.5, 2_000.0);
        manage_symbol(
            &ex,
            &breakout_config(),
            20,
            "ETHUSDC",
            Some(&pos),
            true,
            true,
            &quiet(),
            &quiet_params(),
            &mut Owned::default(),
        )
        .await
        .unwrap();
        assert!(!dir.join(ENTRY_CANDLES_FILE).exists());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_entry_candle_that_cannot_be_saved_means_no_entry() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("fresh-unsaved");
        let _vars = OwnEnv::new(&dir, &[]);
        ENTRY_CANDLE_UNSAVED_ALERTED.store(false, Ordering::SeqCst);
        // A directory where the file should be: the write fails.
        std::fs::create_dir(dir.join(ENTRY_CANDLES_FILE)).unwrap();
        let n = quiet();
        for _ in 0..2 {
            let ex = entry_fake();
            let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
            let mut owned = Owned::load(dir.join(OWNED_FILE));
            run_cycle(
                &ex,
                &breakout_config(),
                20,
                &mut risk,
                &n,
                &quiet_params(),
                no_wallet(),
                &mut owned,
            )
            .await
            .unwrap();
            nothing_placed_or_recorded_except_record(&ex);
            assert!(!owned.has("ETHUSDC"));
            assert!(!Owned::load(dir.join(OWNED_FILE)).has("ETHUSDC"));
        }
        // (The global status tracker may add its own messages from other tests.)
        let sent: Vec<String> = n
            .sent()
            .into_iter()
            .filter(|m| m.contains("Entry candle not saved"))
            .collect();
        assert_eq!(sent.len(), 1, "one alert only: {sent:?}");
        ENTRY_CANDLE_UNSAVED_ALERTED.store(false, Ordering::SeqCst);
    }

    #[test]
    fn the_entry_candle_file_is_read_tolerantly() {
        let dir = state_dir("fresh-load");
        let file = dir.join(ENTRY_CANDLES_FILE);
        std::fs::write(
            &file,
            "ETHUSDC 123\nnonsense\nBTCUSDC x\n\nSOLUSDC 7 8\nXRPUSDC 9\n",
        )
        .unwrap();
        let map = entry_candles_load(&file);
        assert_eq!(map.len(), 2, "{map:?}");
        assert_eq!(map["ETHUSDC"], 123);
        assert_eq!(map["XRPUSDC"], 9);
        assert!(entry_candles_load(&dir.join("missing")).is_empty());
    }

    // ----- scaling into the bot's own winners (PYRAMID_PARTS) -----

    /// Sets the scaling settings and a state directory; clears them on drop,
    /// so a failed assertion cannot leak them into the next test.
    struct OwnEnv(Vec<&'static str>);

    impl OwnEnv {
        fn new(dir: &std::path::Path, settings: &[(&'static str, &str)]) -> Self {
            let mut keys = vec!["STATE_DIR", "PYRAMID_PARTS"];
            std::env::set_var("STATE_DIR", dir);
            std::env::set_var("PYRAMID_PARTS", "3");
            for (k, v) in settings {
                std::env::set_var(k, v);
                keys.push(k);
            }
            Self(keys)
        }
    }

    impl Drop for OwnEnv {
        fn drop(&mut self) {
            for k in &self.0 {
                std::env::remove_var(k);
            }
        }
    }

    /// Steadily falling candles: a short is not covered by them.
    fn falling_candles() -> Vec<Candle> {
        breakout_candles()
            .into_iter()
            .map(|c| Candle {
                open: 3_000.0 - c.open,
                high: 3_000.0 - c.low,
                low: 3_000.0 - c.high,
                close: 3_000.0 - c.close,
                ..c
            })
            .collect()
    }

    /// The bot's ETHUSDC position of 0.1 opened at 2000 with its stop 100
    /// away and a target, the record, and a scaling line (ATR 100: a step is
    /// 50) in `dir`. Market orders fill at `fill` and change the position.
    fn own_setup(short: bool, fill: f64, dir: &std::path::Path) -> (Fake, Owned) {
        let ex = Fake {
            candles: Some(if short {
                falling_candles()
            } else {
                breakout_candles()
            }),
            fill_price: fill,
            grows: true,
            ..Default::default()
        };
        let sign = if short { -1.0 } else { 1.0 };
        let (close, stop, target) = if short {
            (Side::Buy, 2_100.0, 1_800.0)
        } else {
            (Side::Sell, 1_900.0, 2_200.0)
        };
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("ETHUSDC", sign * 0.1, 2_000.0));
        ex.triggers.lock().unwrap().extend([
            order(7, Some(TriggerKind::Stop), close, stop),
            order(8, Some(TriggerKind::TakeProfit), close, target),
        ]);
        let mut owned = Owned::load(dir.join(OWNED_FILE));
        owned.mark("ETHUSDC", short, 0.1).unwrap();
        own_pyramid_save(
            &dir.join(OWN_PYRAMID_FILE),
            &[OwnLeg {
                symbol: "ETHUSDC".into(),
                short,
                first_price: 2_000.0,
                atr: 100.0,
                first_qty: 0.1,
                adds: 0,
                held: 0.1,
                entry: 2_000.0,
                pending: 0.0,
            }],
        )
        .unwrap();
        (ex, owned)
    }

    /// One management pass over the position with the mark at `mark`.
    async fn own_pass(
        ex: &Fake,
        owned: &mut Owned,
        notifier: &Notifier,
        mark: f64,
        adds_allowed: bool,
    ) -> Result<Traded, String> {
        let pos = {
            let mut held = ex.positions.lock().unwrap();
            held[0].mark_price = mark;
            held[0].clone()
        };
        manage_symbol(
            ex,
            &breakout_config(),
            20,
            "ETHUSDC",
            Some(&pos),
            true,
            adds_allowed,
            notifier,
            &quiet_params(),
            owned,
        )
        .await
    }

    /// One whole trading cycle on ETHUSDC with `slots` open positions allowed.
    async fn own_cycle(ex: &Fake, owned: &mut Owned, halted: bool, slots: usize) {
        let mut config = breakout_config();
        config.max_open_positions = slots;
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
        risk.halted = halted;
        run_cycle(
            ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            owned,
        )
        .await
        .unwrap();
    }

    fn markets(ex: &Fake) -> Vec<String> {
        ex.log()
            .into_iter()
            .filter(|c| c.starts_with("market"))
            .collect()
    }

    fn stop_prices(ex: &Fake) -> Vec<f64> {
        ex.triggers
            .lock()
            .unwrap()
            .iter()
            .filter(|o| o.kind == Some(TriggerKind::Stop))
            .map(|o| o.trigger_price)
            .collect()
    }

    fn own_legs(dir: &std::path::Path) -> Vec<OwnLeg> {
        own_pyramid_load(&dir.join(OWN_PYRAMID_FILE))
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_entry_writes_the_scaling_line_only_when_parts_are_set() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-entry");
        let _vars = OwnEnv::new(&dir, &[]);
        let cycle = |ex: Fake| async move {
            let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
            let mut owned = Owned::default();
            run_cycle(
                &ex,
                &breakout_config(),
                20,
                &mut risk,
                &quiet(),
                &quiet_params(),
                no_wallet(),
                &mut owned,
            )
            .await
            .unwrap();
            ex
        };
        let ex = cycle(Fake {
            grows: true,
            ..entry_fake()
        })
        .await;
        let bought = markets(&ex);
        assert_eq!(bought.len(), 1, "{:?}", ex.log());
        let qty: f64 = bought[0].split(' ').nth(2).unwrap().parse().unwrap();
        let candles = breakout_candles();
        let atr = strategy::compute_indicators(&candles, &candles, candles.last().unwrap().close)
            .unwrap()
            .atr_14;
        let legs = own_legs(&dir);
        assert_eq!(
            legs,
            vec![OwnLeg {
                symbol: "ETHUSDC".into(),
                short: false,
                first_price: 1_500.0,
                atr,
                first_qty: qty,
                adds: 0,
                held: qty,
                entry: 1_500.0,
                pending: 0.0,
            }]
        );
        // The line survives a restart: it is read back from the file.
        assert_eq!(own_pyramid_load(&dir.join(OWN_PYRAMID_FILE)), legs);

        // The position cannot be read back: no line, so no adds later.
        let dir2 = state_dir("own-entry-blind");
        std::env::set_var("STATE_DIR", &dir2);
        cycle(entry_fake()).await;
        assert!(!dir2.join(OWN_PYRAMID_FILE).exists());

        // Off: no file and nothing else changes.
        std::env::remove_var("PYRAMID_PARTS");
        let dir3 = state_dir("own-entry-off");
        std::env::set_var("STATE_DIR", &dir3);
        let ex = cycle(Fake {
            grows: true,
            ..entry_fake()
        })
        .await;
        assert_eq!(markets(&ex).len(), 1);
        assert!(!dir3.join(OWN_PYRAMID_FILE).exists());
    }

    #[test]
    fn the_scaling_settings_have_safe_defaults() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _vars = OwnEnv(vec![
            "PYRAMID_PARTS",
            "PYRAMID_STEP_ATR",
            "PYRAMID_KEEP_PCT",
            "PYRAMID_MAX_X",
        ]);
        for off in [None, Some("1"), Some("0"), Some("x"), Some("2.5")] {
            match off {
                Some(v) => std::env::set_var("PYRAMID_PARTS", v),
                None => std::env::remove_var("PYRAMID_PARTS"),
            }
            assert_eq!(OwnPyramid::from_env(), None, "{off:?}");
        }
        std::env::set_var("PYRAMID_PARTS", "3");
        let rule = OwnPyramid::from_env().unwrap();
        assert_eq!(
            (rule.parts, rule.step_atr, rule.keep, rule.max_x),
            (3, 0.5, 0.5, 10.0)
        );
        std::env::set_var("PYRAMID_PARTS", "9");
        std::env::set_var("PYRAMID_STEP_ATR", "0");
        std::env::set_var("PYRAMID_KEEP_PCT", "120");
        std::env::set_var("PYRAMID_MAX_X", "-1");
        let rule = OwnPyramid::from_env().unwrap();
        assert_eq!(
            (rule.parts, rule.step_atr, rule.keep, rule.max_x),
            (5, 0.5, 0.95, 10.0)
        );
        std::env::set_var("PYRAMID_KEEP_PCT", "-5");
        assert_eq!(OwnPyramid::from_env().unwrap().keep, 0.0);
    }

    #[test]
    fn scaling_lines_round_trip_and_bad_lines_are_ignored() {
        let dir = state_dir("own-lines");
        let file = dir.join(OWN_PYRAMID_FILE);
        let legs = vec![
            OwnLeg {
                symbol: "ETHUSDC".into(),
                short: true,
                first_price: 2_000.5,
                atr: 61.25,
                first_qty: 0.1 + 0.2,
                adds: 1,
                held: 0.1 + 0.2,
                entry: 2_000.5,
                pending: 0.0,
            },
            OwnLeg {
                symbol: "BTCUSDC".into(),
                short: false,
                first_price: 45_210.0,
                atr: 1_100.0,
                first_qty: 0.003,
                adds: 0,
                held: 0.003,
                entry: 45_210.0,
                pending: 0.0,
            },
        ];
        own_pyramid_save(&file, &legs).unwrap();
        assert_eq!(own_pyramid_load(&file), legs);
        assert!(!dir.join("own-pyramid.tmp").exists());
        std::fs::write(
            &file,
            "ETHUSDC LONG 1 2 3 0 3 1 0\nBNBUSDC LONG 1 2 3 0\nnonsense\nBTCUSDC SIDEWAYS 1 2 3 0\nSOLUSDC LONG 1 2 3\n\
             XRPUSDC LONG 0 2 3 0\nDOGEUSDC LONG 1 NaN 3 0\nADAUSDC LONG 1 2 3 -1\n\n",
        )
        .unwrap();
        let odd = own_pyramid_load(&file);
        assert_eq!(odd.len(), 1);
        assert_eq!(odd[0].symbol, "ETHUSDC");
        assert!(own_pyramid_load(&dir.join("missing")).is_empty());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_short_adds_one_part_at_each_level_and_never_a_third() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-short");
        let _vars = OwnEnv::new(&dir, &[]);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        let n = quiet();
        // Before the first level (1950): nothing.
        own_pass(&ex, &mut owned, &n, 2_000.0, true).await.unwrap();
        own_pass(&ex, &mut owned, &n, 1_960.0, true).await.unwrap();
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        // At the level: one add, equal notional (0.1 x 2000 / 1950, rounded down).
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(markets(&ex), vec!["market SELL 0.102"], "{:?}", ex.log());
        assert_eq!(own_legs(&dir)[0].adds, 1);
        // The same mark again: the step is used.
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        own_pass(&ex, &mut owned, &n, 1_930.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
        // The next level (2000 - 2 x 50): the second add.
        *ex.fill_price_cell() = 1_900.0;
        own_pass(&ex, &mut owned, &n, 1_900.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 2, "{:?}", ex.log());
        assert_eq!(own_legs(&dir)[0].adds, 2);
        // Three parts in all: no third add however far it runs.
        own_pass(&ex, &mut owned, &n, 1_700.0, true).await.unwrap();
        own_pass(&ex, &mut owned, &n, 1_500.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 2, "{:?}", ex.log());
        let sent = n.sent();
        assert_eq!(sent.len(), 2, "one message per add: {sent:?}");
        assert!(
            sent[0].contains("*ETHUSDC* SHORT add 1/2: `0.102` @ `1950.00`"),
            "{sent:?}"
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_long_adds_one_part_at_each_level_and_never_a_third() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-long");
        let _vars = OwnEnv::new(&dir, &[]);
        let (ex, mut owned) = own_setup(false, 2_050.0, &dir);
        let n = quiet();
        own_pass(&ex, &mut owned, &n, 2_000.0, true).await.unwrap();
        own_pass(&ex, &mut owned, &n, 2_040.0, true).await.unwrap();
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        own_pass(&ex, &mut owned, &n, 2_050.0, true).await.unwrap();
        assert_eq!(markets(&ex), vec!["market BUY 0.097"], "{:?}", ex.log());
        own_pass(&ex, &mut owned, &n, 2_090.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
        *ex.fill_price_cell() = 2_100.0;
        own_pass(&ex, &mut owned, &n, 2_100.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 2, "{:?}", ex.log());
        own_pass(&ex, &mut owned, &n, 2_500.0, true).await.unwrap();
        own_pass(&ex, &mut owned, &n, 3_000.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 2, "{:?}", ex.log());
        assert_eq!(own_legs(&dir)[0].adds, 2);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn one_add_a_cycle_even_when_the_mark_is_past_two_levels() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-per-cycle");
        let _vars = OwnEnv::new(&dir, &[("PYRAMID_PARTS", "4")]);
        let (ex, mut owned) = own_setup(true, 1_890.0, &dir);
        let n = quiet();
        own_pass(&ex, &mut owned, &n, 1_890.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
        assert_eq!(own_legs(&dir)[0].adds, 1);
        // The next cycle takes the second level it is already past.
        own_pass(&ex, &mut owned, &n, 1_890.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 2, "{:?}", ex.log());
        // The third level is 1850: not yet.
        own_pass(&ex, &mut owned, &n, 1_890.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 2, "{:?}", ex.log());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_add_is_capped_by_max_x_and_skipped_when_nothing_fits() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-max-x");
        // Equity 100: the 0.1 held is 195 at the mark; 3x allows 105 more.
        let _vars = OwnEnv::new(&dir, &[("PYRAMID_MAX_X", "3")]);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        own_pass(&ex, &mut owned, &quiet(), 1_950.0, true)
            .await
            .unwrap();
        assert_eq!(markets(&ex), vec!["market SELL 0.053"], "{:?}", ex.log());

        // 2.1x leaves 15: under the 20 minimum. The step is used, no order,
        // and the next cycle does not try again.
        std::env::set_var("PYRAMID_MAX_X", "2.1");
        let dir = state_dir("own-max-x-small");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        own_pass(&ex, &mut owned, &quiet(), 1_950.0, true)
            .await
            .unwrap();
        own_pass(&ex, &mut owned, &quiet(), 1_950.0, true)
            .await
            .unwrap();
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        assert_eq!(own_legs(&dir)[0].adds, 1);
        std::env::remove_var("PYRAMID_MAX_X");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_record_is_raised_before_the_order_and_put_back_when_it_fails() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-record");
        let _vars = OwnEnv::new(&dir, &[]);
        let (mut ex, mut owned) = own_setup(true, 1_950.0, &dir);
        ex.probe = Some(dir.join(OWNED_FILE));
        let n = quiet();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        let log = ex.log();
        let seen = log.iter().position(|c| c.starts_with("record")).unwrap();
        assert_eq!(
            log[seen],
            format!("record Some(\"ETHUSDC SHORT {}\\n\")", 0.1_f64 + 0.102),
            "{log:?}"
        );
        assert!(log[seen + 1].starts_with("market SELL 0.102"), "{log:?}");
        // The record stays raised: the position is bigger now.
        assert!(owned.is_owned(&ex.positions.lock().unwrap()[0]));

        // A failing order: the record goes back, the step stays used, the
        // owner hears of it once, and nothing is retried.
        let dir = state_dir("own-record-fail");
        std::env::set_var("STATE_DIR", &dir);
        let (mut ex, mut owned) = own_setup(true, 1_950.0, &dir);
        ex.market_error = Some("Binance API error -2019: Margin is insufficient".into());
        let n = quiet();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
        assert_eq!(owned.entry_of("ETHUSDC"), Some((true, 0.1)));
        assert_eq!(
            std::fs::read_to_string(dir.join(OWNED_FILE)).unwrap(),
            "ETHUSDC SHORT 0.1\n"
        );
        assert_eq!(own_legs(&dir)[0].adds, 1);
        let sent = n.sent();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("failed"), "{sent:?}");
        assert_eq!(ex.positions.lock().unwrap()[0].amount, -0.1);

        // A rate limit is still the cycle's to back off from.
        let dir = state_dir("own-record-limit");
        std::env::set_var("STATE_DIR", &dir);
        let (mut ex, mut owned) = own_setup(true, 1_950.0, &dir);
        ex.market_error = Some("Binance API error -1003: Too many requests".into());
        let result = own_pass(&ex, &mut owned, &quiet(), 1_950.0, true).await;
        assert!(result.is_err_and(|e| is_rate_limited(&e)));
        assert_eq!(owned.entry_of("ETHUSDC"), Some((true, 0.1)));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_add_that_errors_but_filled_keeps_the_record_and_moves_the_stop() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-err-filled");
        let _vars = OwnEnv::new(&dir, &[]);
        let (mut ex, mut owned) = own_setup(true, 1_950.0, &dir);
        ex.market_error = Some("timeout".into());
        ex.fills_anyway = true;
        let n = quiet();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1);
        // The record stays raised and covers the bigger position.
        assert_eq!(owned.entry_of("ETHUSDC"), Some((true, 0.1 + 0.102)));
        assert!(owned.is_owned(&ex.positions.lock().unwrap()[0]));
        // The stop moved as after a normal fill: average 1974.75 less 12.38.
        let stops = stop_prices(&ex);
        assert_eq!(stops.len(), 1, "{stops:?}");
        assert!((stops[0] - 1_962.37).abs() < 0.02, "{stops:?}");
        let sent = n.sent();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("confirmed from the position"), "{sent:?}");
        // The next cycle keeps managing it: no hand-over, no second order.
        own_cycle(&ex, &mut owned, false, 4).await;
        assert!(owned.has("ETHUSDC"));
        assert_eq!(own_legs(&dir)[0].adds, 1);
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_add_error_with_an_unreadable_position_keeps_the_record() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-err-blind");
        let _vars = OwnEnv::new(&dir, &[]);
        let (mut ex, mut owned) = own_setup(true, 1_950.0, &dir);
        ex.market_error = Some("timeout".into());
        ex.positions_error = true;
        let n = quiet();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
        assert_eq!(owned.entry_of("ETHUSDC"), Some((true, 0.1 + 0.102)));
        assert_eq!(own_legs(&dir)[0].adds, 1);
        let sent = n.sent();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("not confirmed"), "{sent:?}");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_line_must_describe_the_position_it_adds_to() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let n = quiet();
        // A.1: the position is the one on the line: the add goes ahead.
        let dir = state_dir("own-line-same");
        let _vars = OwnEnv::new(&dir, &[]);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
        let l = &own_legs(&dir)[0];
        assert_eq!((l.held, l.pending), (0.1 + 0.102, 0.0));
        assert!((l.entry - 1_974.752).abs() < 1e-3, "{l:?}");

        // A.2: bigger than the line says, still the record's: an add filled
        // that the line never heard of. Taken as the fill: stop moved, line
        // and record follow the position, no new add.
        let dir = state_dir("own-line-bigger");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        {
            let mut held = ex.positions.lock().unwrap();
            held[0].amount = -0.202;
            held[0].entry_price = 1_974.75;
        }
        owned.mark("ETHUSDC", true, 0.1 + 0.102).unwrap();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        let stops = stop_prices(&ex);
        assert_eq!(stops.len(), 1);
        assert!((stops[0] - 1_962.37).abs() < 0.02, "{stops:?}");
        let l = &own_legs(&dir)[0];
        assert_eq!(
            (l.held, l.entry, l.pending, l.adds),
            (0.202, 1_974.75, 0.0, 0)
        );
        assert_eq!(owned.entry_of("ETHUSDC"), Some((true, 0.202)));

        // A.3: smaller, or at another price: not this trade. The line goes
        // and nothing else happens.
        for (name, amount, entry) in [
            ("own-line-smaller", -0.05, 2_000.0),
            ("own-line-price", -0.1, 1_900.0),
        ] {
            let dir = state_dir(name);
            std::env::set_var("STATE_DIR", &dir);
            let (ex, mut owned) = own_setup(true, 1_900.0, &dir);
            {
                let mut held = ex.positions.lock().unwrap();
                held[0].amount = amount;
                held[0].entry_price = entry;
            }
            own_pass(&ex, &mut owned, &n, 1_900.0, true).await.unwrap();
            assert!(markets(&ex).is_empty(), "{name}: {:?}", ex.log());
            assert!(own_legs(&dir).is_empty(), "{name}");
            assert_eq!(stop_prices(&ex), vec![2_100.0], "{name}");
            assert!(!ex.log().iter().any(|c| c.starts_with("cancel")), "{name}");
            assert_eq!(owned.entry_of("ETHUSDC"), Some((true, 0.1)), "{name}");
        }

        // The scenario: the bot's short stopped out, the owner opened a short
        // on the pair no bigger than the record before a flat cycle ran.
        let dir = state_dir("own-line-owner");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, mut owned) = own_setup(true, 1_900.0, &dir);
        {
            let mut held = ex.positions.lock().unwrap();
            held[0].amount = -0.08;
            held[0].entry_price = 1_990.0;
            held[0].mark_price = 1_900.0;
        }
        own_cycle(&ex, &mut owned, false, 4).await;
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        assert_eq!(stop_prices(&ex), vec![2_100.0]);
        assert!(own_legs(&dir).is_empty());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_stop_that_could_not_be_moved_is_kept_and_retried() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-pending");
        let _vars = OwnEnv::new(&dir, &[]);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        *ex.reject_stop_once.lock().unwrap() = (1_962.37, 4);
        let n = quiet();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1);
        // The old stop was put back; the wanted level waits in the file.
        assert_eq!(stop_prices(&ex), vec![2_100.0]);
        let text = std::fs::read_to_string(dir.join(OWN_PYRAMID_FILE)).unwrap();
        let fields: Vec<&str> = text.split_whitespace().collect();
        assert_eq!(fields.len(), 9, "{text}");
        assert!(
            (fields[8].parse::<f64>().unwrap() - 1_962.376).abs() < 1e-3,
            "{text}"
        );
        // The message says so (sent after the stop was tried).
        let sent = n.sent();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("stop NOT moved yet"), "{sent:?}");
        // A new process, the next cycle: retried before anything else, once.
        let mut owned = Owned::load(dir.join(OWNED_FILE));
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        let stops = stop_prices(&ex);
        assert_eq!(stops.len(), 1);
        assert!((stops[0] - 1_962.37).abs() < 0.02, "{stops:?}");
        assert_eq!(own_legs(&dir)[0].pending, 0.0);
        assert_eq!(markets(&ex).len(), 1, "no second add: {:?}", ex.log());
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(count(&ex, "cancel"), 2, "no third attempt: {:?}", ex.log());
    }

    /// The short after an add whose stop could not be placed: 0.202 held at
    /// 1974.752, the line pending at 1962.37, the old stop still at 2100.
    fn own_pending_setup(dir: &std::path::Path) -> (Fake, Owned) {
        let (ex, mut owned) = own_setup(true, 1_950.0, dir);
        {
            let mut held = ex.positions.lock().unwrap();
            held[0].amount = -0.202;
            held[0].entry_price = 1_974.752;
            held[0].mark_price = 1_950.0;
        }
        owned.mark("ETHUSDC", true, 0.202).unwrap();
        let mut legs = own_legs(dir);
        legs[0].adds = 1;
        legs[0].held = 0.202;
        legs[0].entry = 1_974.752;
        legs[0].pending = 1_962.37;
        own_pyramid_save(&dir.join(OWN_PYRAMID_FILE), &legs).unwrap();
        (ex, owned)
    }

    /// The pending stop is placed and cleared, and nothing was bought.
    fn assert_pending_placed(ex: &Fake, dir: &std::path::Path, what: &str) {
        let stops = stop_prices(ex);
        assert_eq!(stops.len(), 1, "{what}: {stops:?}");
        assert!((stops[0] - 1_962.37).abs() < 0.02, "{what}: {stops:?}");
        assert_eq!(own_legs(dir)[0].pending, 0.0, "{what}");
        assert!(markets(ex).is_empty(), "{what}: no add: {:?}", ex.log());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_pending_stop_is_retried_whatever_switches_adds_off() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let n = quiet();
        // Paused.
        let dir = state_dir("own-retry-paused");
        let _vars = OwnEnv::new(&dir, &[]);
        let (ex, mut owned) = own_pending_setup(&dir);
        std::env::set_var("PAUSE_ENTRIES", "true");
        own_cycle(&ex, &mut owned, false, 4).await;
        std::env::remove_var("PAUSE_ENTRIES");
        assert_pending_placed(&ex, &dir, "paused");
        // Halted.
        let dir = state_dir("own-retry-halted");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, mut owned) = own_pending_setup(&dir);
        own_cycle(&ex, &mut owned, true, 4).await;
        assert_pending_placed(&ex, &dir, "halted");
        // The lock has sold part of it.
        let dir = state_dir("own-retry-locked");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, mut owned) = own_pending_setup(&dir);
        let pos = ex.positions.lock().unwrap()[0].clone();
        mark_locked(&dir.join(LOCK_FILE), &pos);
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_pending_placed(&ex, &dir, "locked");
        // No candles.
        let dir = state_dir("own-retry-blind");
        std::env::set_var("STATE_DIR", &dir);
        let (mut ex, mut owned) = own_pending_setup(&dir);
        ex.klines_error = Some("down".into());
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_pending_placed(&ex, &dir, "no candles");
        // PYRAMID_PARTS unset: the feature is off, the pending stop is not.
        let dir = state_dir("own-retry-off");
        std::env::set_var("STATE_DIR", &dir);
        std::env::remove_var("PYRAMID_PARTS");
        let (ex, mut owned) = own_pending_setup(&dir);
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_pending_placed(&ex, &dir, "parts unset");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_pending_retry_places_the_stop_but_never_adds() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-retry-noadd");
        let _vars = OwnEnv::new(&dir, &[]);
        let (ex, mut owned) = own_pending_setup(&dir);
        // Far enough that a second add is due, but adds are off.
        own_pass(&ex, &mut owned, &quiet(), 1_800.0, false)
            .await
            .unwrap();
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        assert_eq!(own_legs(&dir)[0].adds, 1);
        assert_eq!(own_legs(&dir)[0].pending, 0.0);
        // A failing stop is a warning, kept for the next cycle.
        let dir = state_dir("own-retry-fail");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, mut owned) = own_pending_setup(&dir);
        *ex.reject_stop_once.lock().unwrap() = (1_962.37, 4);
        own_pass(&ex, &mut owned, &quiet(), 1_950.0, false)
            .await
            .unwrap();
        assert_eq!(own_legs(&dir)[0].pending, 1_962.37);
        assert_eq!(stop_prices(&ex), vec![2_100.0]);
    }

    /// Nothing was placed, moved, cancelled or bought.
    fn no_order_touched(ex: &Fake, what: &str) {
        let log = ex.log();
        assert!(
            !log.iter().any(|c| c.starts_with("trigger")
                || c.starts_with("cancel")
                || c.starts_with("market")),
            "{what}: {log:?}"
        );
        assert_eq!(stop_prices(ex), vec![2_100.0], "{what}");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_pending_retry_leaves_a_position_that_is_not_the_bots() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let n = quiet();
        // The line matches the position and has a stop pending, but there is
        // no record (his position), or a smaller one (he added to it).
        for (name, record) in [
            ("own-notmine-none", None),
            ("own-notmine-smaller", Some(0.1)),
        ] {
            let dir = state_dir(name);
            let _vars = OwnEnv::new(&dir, &[]);
            let (ex, _) = own_pending_setup(&dir);
            let mut owned = Owned::default();
            if let Some(qty) = record {
                owned.mark("ETHUSDC", true, qty).unwrap();
            }
            own_pass(&ex, &mut owned, &n, 1_950.0, false).await.unwrap();
            no_order_touched(&ex, name);
            assert_eq!(own_legs(&dir)[0].pending, 1_962.37, "{name}");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_fill_the_line_did_not_know_of_is_not_taken_on_a_position_that_is_not_the_bots() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-notmine-bigger");
        let _vars = OwnEnv::new(&dir, &[]);
        // The line says 0.1; the position is 0.202 and no record covers it.
        let (ex, _) = own_setup(true, 1_950.0, &dir);
        {
            let mut held = ex.positions.lock().unwrap();
            held[0].amount = -0.202;
            held[0].entry_price = 1_974.75;
        }
        let mut owned = Owned::default();
        own_pass(&ex, &mut owned, &quiet(), 1_950.0, false)
            .await
            .unwrap();
        no_order_touched(&ex, "bigger, not owned");
        assert!(own_legs(&dir).is_empty(), "the line is dropped");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_pending_retry_leaves_a_position_the_line_does_not_describe() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let n = quiet();
        for (name, amount, entry) in [
            ("own-retry-smaller", -0.15, 1_974.752),
            ("own-retry-price", -0.202, 1_900.0),
        ] {
            let dir = state_dir(name);
            let _vars = OwnEnv::new(&dir, &[]);
            let (ex, mut owned) = own_pending_setup(&dir);
            {
                let mut held = ex.positions.lock().unwrap();
                held[0].amount = amount;
                held[0].entry_price = entry;
            }
            own_pass(&ex, &mut owned, &n, 1_950.0, false).await.unwrap();
            assert_eq!(stop_prices(&ex), vec![2_100.0], "{name}");
            assert!(!ex.log().iter().any(|c| c.starts_with("cancel")), "{name}");
            assert!(own_legs(&dir).is_empty(), "{name}: the line is dropped");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_entry_on_the_line_may_differ_by_five_hundredths_of_a_percent() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let n = quiet();
        // 0.04 %: still this position. 0.06 %: another trade.
        for (name, entry, kept) in [
            ("own-tol-in", 2_000.0 * 1.0004, true),
            ("own-tol-out", 2_000.0 * 1.0006, false),
            ("own-tol-low-in", 2_000.0 * 0.9996, true),
            ("own-tol-low-out", 2_000.0 * 0.9994, false),
        ] {
            let dir = state_dir(name);
            let _vars = OwnEnv::new(&dir, &[]);
            let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
            ex.positions.lock().unwrap()[0].entry_price = entry;
            own_pass(&ex, &mut owned, &n, 1_990.0, true).await.unwrap();
            assert_eq!(own_legs(&dir).len(), usize::from(kept), "{name}");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_message_follows_the_stop_move_and_says_where_the_stop_is() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-message");
        let _vars = OwnEnv::new(&dir, &[]);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        let n = quiet();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        let sent = n.sent();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("stop `1962.37`"), "{sent:?}");
        // The stop was placed before the message was sent.
        let log = ex.log();
        assert!(
            log.iter().any(|c| c.starts_with("trigger Stop BUY 1962")),
            "{log:?}"
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_record_follows_what_filled_and_a_later_owner_add_is_handed_over() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-slack");
        let _vars = OwnEnv::new(&dir, &[]);
        let (mut ex, mut owned) = own_setup(true, 1_950.0, &dir);
        ex.fill_share = 0.5;
        ex.probe = Some(dir.join(OWNED_FILE));
        own_pass(&ex, &mut owned, &quiet(), 1_950.0, true)
            .await
            .unwrap();
        // Before the order: held + planned. After: held + filled.
        let log = ex.log();
        assert!(
            log.iter()
                .any(|c| c == &format!("record Some(\"ETHUSDC SHORT {}\\n\")", 0.1_f64 + 0.102)),
            "{log:?}"
        );
        assert_eq!(owned.entry_of("ETHUSDC"), Some((true, 0.1 + 0.051)));
        assert_eq!(
            std::fs::read_to_string(dir.join(OWNED_FILE)).unwrap(),
            format!("ETHUSDC SHORT {}\n", 0.1_f64 + 0.051)
        );
        assert!(owned.is_owned(&ex.positions.lock().unwrap()[0]));
        // The owner adds a little by hand: bigger than the record, so his.
        ex.positions.lock().unwrap()[0].amount -= 0.01;
        own_cycle(&ex, &mut owned, false, 4).await;
        assert!(!owned.has("ETHUSDC"));
        assert!(own_legs(&dir).is_empty());
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
    }

    #[test]
    fn the_stop_warning_is_for_liquidation_only_on_the_bots_own_pairs() {
        let pos = FuturesPosition {
            symbol: "BTCUSDC".into(),
            amount: -0.2468,
            entry_price: 47_798.5,
            mark_price: 47_372.0,
            liquidation_price: 50_070.5,
        };
        // The stop 0.7 % from the mark, as right after an add.
        let near_stop = vec![(
            "BTCUSDC".to_string(),
            vec![TriggerOrder {
                id: 1,
                kind: Some(TriggerKind::Stop),
                side: Side::Buy,
                trigger_price: 47_700.0,
                quantity: 0.0,
            }],
        )];
        let fresh = || StatusClock {
            hourly: 0,
            seen: Default::default(),
            warned: Vec::new(),
            started: false,
        };
        let warned = |out: &[String]| out.iter().any(|m| m.contains("Nær SL eller likvidasjon"));
        let own = BTreeSet::from(["BTCUSDC".to_string()]);
        let theirs = BTreeSet::new();
        let t0 = 10 * HOUR_MS;
        let p = std::slice::from_ref(&pos);
        // The bot's own: near the stop is by design.
        assert!(!warned(&status_with(&mut fresh(), t0, p, &near_stop, &own)));
        // The owner's: near the stop is a warning.
        assert!(warned(&status_with(
            &mut fresh(),
            t0,
            p,
            &near_stop,
            &theirs
        )));
        // The bot's own, near liquidation: still a warning.
        let near_liq = FuturesPosition {
            liquidation_price: 47_700.0,
            ..pos.clone()
        };
        assert!(warned(&status_with(
            &mut fresh(),
            t0,
            std::slice::from_ref(&near_liq),
            &near_stop,
            &own
        )));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_stop_after_an_add_keeps_half_of_the_gain_and_only_tightens() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Short: 0.1 from 2000, mark 1950, add 0.102 at 1950. Gain before the
        // add 5; average 398.9 / 0.202 = 1974.75; half of 5 over 0.202 is
        // 12.38 below it: 1962.37 (the tick below 1962.376).
        let dir = state_dir("own-stop-short");
        let _vars = OwnEnv::new(&dir, &[]);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        own_pass(&ex, &mut owned, &quiet(), 1_950.0, true)
            .await
            .unwrap();
        let stops = stop_prices(&ex);
        assert_eq!(stops.len(), 1, "{stops:?}");
        assert!((stops[0] - 1_962.37).abs() < 1e-6, "{stops:?}");
        // The worked rule itself.
        let (avg, level) = own_add_stop(true, 0.1, 2_000.0, 1_950.0, 0.102, 1_950.0, 0.5);
        assert!((avg - 1_974.752).abs() < 1e-3 && (level - 1_962.376).abs() < 1e-3);

        // Long: 0.1 from 2000, mark 2050, add 0.097 at 2050: average
        // 398.85 / 0.197 = 2024.62, half of 5 over 0.197 is 12.69 above it (2037.31).
        let dir = state_dir("own-stop-long");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, mut owned) = own_setup(false, 2_050.0, &dir);
        own_pass(&ex, &mut owned, &quiet(), 2_050.0, true)
            .await
            .unwrap();
        let stops = stop_prices(&ex);
        assert_eq!(stops.len(), 1, "{stops:?}");
        assert!((stops[0] - 2_037.31).abs() < 1e-6, "{stops:?}");

        // A stop already tighter than the rule is left alone.
        let dir = state_dir("own-stop-tight");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        ex.triggers.lock().unwrap()[0].trigger_price = 1_955.0;
        own_pass(&ex, &mut owned, &quiet(), 1_950.0, true)
            .await
            .unwrap();
        assert_eq!(markets(&ex).len(), 1);
        assert_eq!(stop_prices(&ex), vec![1_955.0]);
        assert!(!ex.log().iter().any(|c| c.starts_with("cancel")));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_add_is_refused_when_the_stop_would_lie_beyond_liquidation() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Keep 0: the stop goes to the new average. With 1.5 of equity the
        // liquidation of 0.202 sits under that average, so no add.
        let dir = state_dir("own-liq");
        let _vars = OwnEnv::new(
            &dir,
            &[("PYRAMID_KEEP_PCT", "0"), ("PYRAMID_MAX_X", "1000")],
        );
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        *ex.account_after.lock().unwrap() = Some(FuturesAccount {
            equity: 1.5,
            available: 1.5,
        });
        let n = quiet();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        assert_eq!(own_legs(&dir)[0].adds, 1, "the step is used");
        assert_eq!(owned.entry_of("ETHUSDC"), Some((true, 0.1)));
        // The same position with the equity to carry it takes the add.
        let dir = state_dir("own-liq-ok");
        std::env::set_var("STATE_DIR", &dir);
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn no_add_without_a_line_after_the_lock_or_on_the_wrong_side() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-gates");
        let _vars = OwnEnv::new(&dir, &[]);
        let n = quiet();
        // No line: a position from before the feature is left as it is.
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        std::fs::remove_file(dir.join(OWN_PYRAMID_FILE)).unwrap();
        own_pass(&ex, &mut owned, &n, 1_900.0, true).await.unwrap();
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        assert!(!dir.join(OWN_PYRAMID_FILE).exists());
        // A line for the other side is not this position's.
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        let mut legs = own_legs(&dir);
        legs[0].short = false;
        own_pyramid_save(&dir.join(OWN_PYRAMID_FILE), &legs).unwrap();
        own_pass(&ex, &mut owned, &n, 1_900.0, true).await.unwrap();
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        // The lock sold part of it: no more adds.
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        let pos = ex.positions.lock().unwrap()[0].clone();
        mark_locked(&dir.join(LOCK_FILE), &pos);
        own_pass(&ex, &mut owned, &n, 1_900.0, true).await.unwrap();
        assert!(markets(&ex).is_empty(), "{:?}", ex.log());
        // Control: without the lock line the same pass adds.
        clear_locks(&dir.join(LOCK_FILE), "ETHUSDC");
        own_pass(&ex, &mut owned, &n, 1_900.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn no_add_while_paused_or_halted_but_a_full_book_does_not_block_one() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-paused");
        let _vars = OwnEnv::new(&dir, &[]);
        // Paused: managed, never added to.
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        ex.positions.lock().unwrap()[0].mark_price = 1_950.0;
        std::env::set_var("PAUSE_ENTRIES", "true");
        own_cycle(&ex, &mut owned, false, 4).await;
        std::env::remove_var("PAUSE_ENTRIES");
        assert!(markets(&ex).is_empty(), "paused: {:?}", ex.log());
        // Halted by the daily drawdown: the same.
        own_cycle(&ex, &mut owned, true, 4).await;
        assert!(markets(&ex).is_empty(), "halted: {:?}", ex.log());
        // One slot, and it is taken by this very position: the add goes ahead.
        own_cycle(&ex, &mut owned, false, 1).await;
        assert_eq!(markets(&ex).len(), 1, "full book: {:?}", ex.log());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_state_survives_a_restart_and_goes_with_the_position() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-restart");
        let _vars = OwnEnv::new(&dir, &[]);
        let n = quiet();
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1);
        // A new process: record and line are read back from their files.
        let mut owned = Owned::load(dir.join(OWNED_FILE));
        own_pass(&ex, &mut owned, &n, 1_950.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
        *ex.fill_price_cell() = 1_900.0;
        own_pass(&ex, &mut owned, &n, 1_900.0, true).await.unwrap();
        assert_eq!(markets(&ex).len(), 2, "{:?}", ex.log());

        // Flat: the line goes with the pair, with or without a record.
        let dir = state_dir("own-flat");
        std::env::set_var("STATE_DIR", &dir);
        let (_, mut owned) = own_setup(true, 1_950.0, &dir);
        own_cycle(&Fake::default(), &mut owned, false, 4).await;
        assert!(own_legs(&dir).is_empty());
        assert!(!owned.has("ETHUSDC"));
        let (_, mut owned) = own_setup(true, 1_950.0, &dir);
        owned.clear("ETHUSDC").unwrap();
        own_cycle(&Fake::default(), &mut owned, false, 4).await;
        assert!(own_legs(&dir).is_empty(), "no record, still dropped");

        // Handed over: bigger than the record, then a record on the other side.
        for (name, amount) in [("own-bigger", -0.15), ("own-stale", 0.1)] {
            let dir = state_dir(name);
            std::env::set_var("STATE_DIR", &dir);
            let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
            ex.positions.lock().unwrap()[0].amount = amount;
            ex.positions.lock().unwrap()[0].mark_price = 1_900.0;
            own_cycle(&ex, &mut owned, false, 4).await;
            assert!(own_legs(&dir).is_empty(), "{name}: line kept");
            assert!(!owned.has("ETHUSDC"), "{name}");
            assert!(markets(&ex).is_empty(), "{name}: {:?}", ex.log());
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_owners_positions_get_no_add_and_the_watch_pyramid_still_skips_the_bots() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("own-owner");
        let _vars = OwnEnv::new(
            &dir,
            &[("WATCH_PYRAMID_STEP_PCT", "5"), ("WATCH_PYRAMID_MAX", "3")],
        );
        let (ex, mut owned) = own_setup(true, 1_950.0, &dir);
        // The owner's short on another pair, well past a level; even a
        // scaling line for it is no licence (it has no record).
        ex.positions.lock().unwrap()[0].mark_price = 1_950.0;
        ex.positions
            .lock()
            .unwrap()
            .push(foreign_position("BTCUSDC", -0.1, 2_000.0));
        let mut legs = own_legs(&dir);
        legs.push(OwnLeg {
            symbol: "BTCUSDC".into(),
            first_price: 2_000.0,
            ..legs[0].clone()
        });
        own_pyramid_save(&dir.join(OWN_PYRAMID_FILE), &legs).unwrap();
        *ex.account_after.lock().unwrap() = Some(FuturesAccount {
            equity: 120.0,
            available: 100.0,
        });
        let mut config = breakout_config();
        pairs(&mut config, &["ETHUSDC", "BTCUSDC"]);
        let mut risk = RiskManager::with_risk_per_trade(100.0, 0.01);
        run_cycle(
            &ex,
            &config,
            20,
            &mut risk,
            &quiet(),
            &quiet_params(),
            no_wallet(),
            &mut owned,
        )
        .await
        .unwrap();
        // One order: the bot's own add on ETH. The watch pyramid left that
        // pair alone, and neither touched the owner's BTC short.
        assert_eq!(markets(&ex), vec!["market SELL 0.102"], "{:?}", ex.log());
        let btc: Vec<f64> = ex
            .positions
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.symbol == "BTCUSDC")
            .map(|p| p.amount)
            .collect();
        assert_eq!(btc, vec![-0.1]);
        assert!(!owned.has("BTCUSDC"));
    }

    /// The bot's own ETHUSDC position, as `Owned` after it opened one.
    fn owned_eth() -> Owned {
        let mut owned = Owned::default();
        owned.mark("ETHUSDC", true, 1_000.0).unwrap();
        owned
    }

    fn test_config() -> Config {
        Config {
            base_url: String::new(),
            api_key: String::new(),
            api_secret: String::new(),
            quote_asset: "USDC".into(),
            trading_pairs: vec!["ETHUSDC".into()],
            poll_interval_secs: 900,
            backtest_mode: false,
            risk_per_trade: 0.01,
            trend_interval: "4h".into(),
            signal_interval: "15m".into(),
            max_open_positions: 4,
            daily_drawdown_limit: 0.05,
            strategy: StrategyKind::TrendPullback,
        }
    }

    // ----- spread gate (MAX_SPREAD_BPS) -----

    fn book_of(bid: f64, ask: f64) -> Fake {
        Fake {
            book: Some((bid, ask)),
            ..entry_fake()
        }
    }

    #[test]
    fn the_spread_gate_reads_its_setting_and_the_book() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (v, want) in [
            ("", None),
            ("0", None),
            ("abc", None),
            ("-5", None),
            ("NaN", None),
            ("20", Some(20.0)),
        ] {
            std::env::set_var("MAX_SPREAD_BPS", v);
            assert_eq!(max_spread_bps(), want, "{v}");
        }
        std::env::remove_var("MAX_SPREAD_BPS");
        assert_eq!(max_spread_bps(), None);
        let x = spread_bps(99.0, 101.0).unwrap();
        assert!((x - 200.0).abs() < 1e-9, "{x}");
        for (b, a) in [
            (0.0, 1.0),
            (1.0, 0.0),
            (f64::NAN, 1.0),
            (1.0, f64::INFINITY),
            (2.0, 1.0),
            (-1.0, 1.0),
        ] {
            assert!(spread_bps(b, a).is_none(), "{b} {a}");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn with_the_spread_gate_off_no_book_is_read_and_the_entry_proceeds() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("spread-off");
        let _vars = OwnEnv::new(&dir, &[]);
        for v in [None, Some(""), Some("0"), Some("junk")] {
            match v {
                Some(v) => std::env::set_var("MAX_SPREAD_BPS", v),
                None => std::env::remove_var("MAX_SPREAD_BPS"),
            }
            let dir = state_dir("spread-off-run");
            std::env::set_var("STATE_DIR", &dir);
            // A hopeless book and a failing call: neither may matter.
            let ex = Fake {
                book: Some((1.0, 9_999.0)),
                book_error: Some("must not be asked".into()),
                ..entry_fake()
            };
            live_cycle(&ex, &breakout_config(), &quiet_params()).await;
            assert_eq!(count(&ex, "book"), 0, "{v:?}: {:?}", ex.log());
            assert_eq!(markets(&ex).len(), 1, "{v:?}: {:?}", ex.log());
        }
        std::env::remove_var("MAX_SPREAD_BPS");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_spread_under_the_limit_enters() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("spread-under");
        let _vars = OwnEnv::new(&dir, &[("MAX_SPREAD_BPS", "20")]);
        // 10 bps wide.
        let ex = book_of(1_499.25, 1_500.75);
        live_cycle(&ex, &breakout_config(), &quiet_params()).await;
        assert_eq!(count(&ex, "book"), 1, "{:?}", ex.log());
        assert_eq!(markets(&ex).len(), 1, "{:?}", ex.log());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_spread_over_the_limit_skips_and_keeps_the_candle() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_ms();
        let close = now - 120_000;
        let dir = state_dir("spread-over");
        let _vars = OwnEnv::new(&dir, &[("MAX_SPREAD_BPS", "20")]);
        // 100 bps wide.
        let wide = Fake {
            candles: Some(breakout_candles_closing_at(close)),
            ..book_of(1_492.5, 1_507.5)
        };
        live_cycle(&wide, &breakout_config(), &quiet_params()).await;
        assert_eq!(count(&wide, "book"), 1, "{:?}", wide.log());
        nothing_placed_or_recorded(&wide, &dir, "wide spread");
        assert_eq!(used_candle(&dir), None, "the candle must stay unused");
        // The book recovers on a later poll: the same candle still enters.
        let tight = entry_fake_closing_at(close);
        live_cycle(&tight, &breakout_config(), &quiet_params()).await;
        assert_eq!(markets(&tight).len(), 1, "{:?}", tight.log());
        assert_eq!(used_candle(&dir), Some(close));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn an_unreadable_book_means_no_entry() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (i, (bid, ask)) in [
            (1_500.5, 1_499.5),
            (0.0, 1_500.0),
            (1_500.0, 0.0),
            (f64::NAN, 1_500.0),
            (1_500.0, f64::NAN),
            (f64::INFINITY, f64::INFINITY),
        ]
        .into_iter()
        .enumerate()
        {
            let dir = state_dir(&format!("spread-bad-{i}"));
            let _vars = OwnEnv::new(&dir, &[("MAX_SPREAD_BPS", "20")]);
            let ex = book_of(bid, ask);
            live_cycle(&ex, &breakout_config(), &quiet_params()).await;
            assert_eq!(count(&ex, "book"), 1, "{bid} {ask}");
            nothing_placed_or_recorded(&ex, &dir, "bad book");
            assert_eq!(used_candle(&dir), None, "{bid} {ask}");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_failing_book_call_means_no_entry() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("spread-error");
        let _vars = OwnEnv::new(&dir, &[("MAX_SPREAD_BPS", "20")]);
        let ex = Fake {
            book_error: Some("HTTP error: timeout".into()),
            ..entry_fake()
        };
        live_cycle(&ex, &breakout_config(), &quiet_params()).await;
        assert_eq!(count(&ex, "book"), 1);
        nothing_placed_or_recorded(&ex, &dir, "book error");
        assert_eq!(used_candle(&dir), None);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_rate_limited_book_call_reaches_the_back_off() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("spread-limited");
        let _vars = OwnEnv::new(&dir, &[("MAX_SPREAD_BPS", "20")]);
        let ex = Fake {
            book_error: Some("Binance API error -1003: Too many requests".into()),
            ..entry_fake()
        };
        let err = manage_symbol(
            &ex,
            &breakout_config(),
            20,
            "ETHUSDC",
            None,
            true,
            true,
            &quiet(),
            &quiet_params(),
            &mut Owned::default(),
        )
        .await
        .unwrap_err();
        assert!(is_rate_limited(&err), "{err}");
        nothing_placed_or_recorded(&ex, &dir, "rate limited book");
        assert_eq!(used_candle(&dir), None);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_spread_gate_leaves_held_positions_alone() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = state_dir("spread-held");
        let _vars = OwnEnv::new(&dir, &[("MAX_SPREAD_BPS", "20")]);
        // A held position (the owner's, no record) is managed without the
        // entry path, so a wide book is never looked at.
        let ex = Fake {
            book: Some((1.0, 9_999.0)),
            book_error: Some("must not be asked".into()),
            ..entry_fake()
        };
        ex.positions.lock().unwrap().push(FuturesPosition {
            symbol: "ETHUSDC".into(),
            amount: 0.01,
            entry_price: 1_400.0,
            mark_price: 1_500.0,
            liquidation_price: 0.0,
        });
        live_cycle(&ex, &breakout_config(), &quiet_params()).await;
        assert_eq!(count(&ex, "book"), 0, "{:?}", ex.log());
    }
}
