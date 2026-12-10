# Tempest

Owner: **Naing ENK** (100 %). HQ and standing rules: `tintun2602/playbook`
(`CLAUDE.md`, project register `PROJECTS.md`). In short: keep working and ask
only for what needs a person; check state with a tool before reporting it;
commits authored as Tintun <tintunn26@gmail.com> with no AI attribution or
model names; secrets never in chat, logs or git.

Rust trading bot for Binance USDⓈ-M futures (USDC perpetuals), long and
short. The owner (Tintun) treats the account as fun money he has written
off; risk settings are his call. Explain consequences once, then do what he
asks.

## Where it runs

- **Server:** Hetzner CX23, Nuremberg, `2.31.125.21`, Ubuntu 24.04. Repo at
  `/opt/tempest`, settings and secrets in `/etc/tempest/bot.env` (never in
  git). Setup and day-to-day commands: `deploy/hetzner/README.md`.
- **Deploys itself:** a timer runs `deploy/hetzner/deploy.sh` every 5
  minutes; a new commit on `master` is live within ~5 minutes (plus build).
  `deploy.sh` re-executes itself from the new commit and runs `apply.sh`, so
  server-side setup (cron jobs etc.) also changes by pushing to master.
  Pushing to master is therefore a production deploy: run `cargo test` and
  `cargo clippy --all-targets` first.
- **Status back:** the server pushes `status.md` (bot state, trades, errors,
  settings without secrets, and in watch mode his positions with their stop and
  target orders) to the private repo `tintun2602/diablo` every 10 minutes
  and a minute after every deploy, including the nightly lab's `LAB_REPORT`.
  Read it there; there is no other access
  to the server from a cloud session.
- **On the server itself** the owner runs Claude Code as root
  (`ssh tempest`, `cd /opt/tempest && claude`) for secrets and one-off fixes.
- Railway (the old host) is deleted. Its shared IP got the bot rate-limited
  and banned by Binance.

## Live settings

In git, `deploy/hetzner/settings.env` (wins over bot.env; change by pushing):
`TRADING_PAIRS` = BTC, ETH, BNB, XRP (owner, 2026-11-14 evening; the lab's
ten pairs before that, so its numbers are not confirmed for these four), `MAX_OPEN_POSITIONS=2` (owner, 2026-12-07; 3 from 2026-11-20),
`TREND_INTERVAL=1d`, `SIGNAL_INTERVAL=4h` (owner, 2026-11-07). Each position
gets at most a third of the margin (equity / MAX_OPEN_POSITIONS).
`BREAKEVEN_ROI_PCT=75`: at +75 % on margin (2.5 % at 30x) the stop moves to the entry
(owner, 2026-12-10 with 30x; 125 at 50x from 2026-12-07; 50 at 20x from 2026-12-05 after a lab test beat 100 in every large period; 100 from 2026-11-10; a stop already at or past the entry is left alone).
`KEEP_PROFIT_PCT=50`, `KEEP_FROM_ROI_PCT=75` (owner, 2026-12-05; 75 = 2.5 % at 30x from 2026-12-10): from that ROI the stop keeps half of the gain
at the mark (tightening only, so half of the best gain seen at the 5-minute polls).
`TRAILING_STOP_ATR=2` (owner, 2026-11-20; 3 from 2026-11-19): no fixed target; the stop trails the
mark at 2 x the trend ATR, tightening only, moved at most every 0.1 ATR.
**Whose position (2026-12-10):** the bot manages only positions it opened itself, remembered as
`SYMBOL LONG|SHORT` in `/var/lib/tempest/owned-positions.txt` (written just before the entry order,
cleared when the pair is flat again; if it cannot be written the bot does not enter and says so once
on Telegram). Any other position on the trading pairs is the owner's manual trade: the trading loop
never touches it (no stop, no exit, no cancel, no leverage change at startup, and orders resting on a
flat pair without a record are left alone); it still counts toward `MAX_OPEN_POSITIONS` and gets the
watch services below (Telegram status, stop guard, pyramid). After its own position is gone the bot
cancels only what is certainly its own: close-position stop/target orders on that position's closing
side, one by one, never plain or sized orders (`cancel_own_leftovers`); `FORCE_CLOSE=true` still
closes and cancels everything. The bot's own positions get the Telegram status too, without the
new/closed/SL/TP messages it already sends itself; a stop-out is announced by the status. A manual
add on a pair where the bot holds a position becomes part of the bot's trade; a manual trade opened
on the same pair and side within one poll after the bot's own position closed is adopted. First
deployed on a flat account, so nothing needed migrating; a position without a record is always
treated as the owner's.
`WATCH_ONLY=false` and `PAUSE_ENTRIES=false` (owner, 2026-12-10, «test og trade i vei»: the bot trades its own signals again; his manual trades had taken futures from ~950 to 66). Watch mode, `WATCH_ONLY=true` (owner, 2026-12-07 to 12-10): the bot only watches; on Telegram it sends the status of his own open positions (every `WATCH_STATUS_MIN`=60 minutes, on events: opened, closed, SL/TP changed, a 1 % move, on open/close, and a warning within 1 % of SL or 2 % of liquidation), signal alerts only with `WATCH_SIGNALS=true` (owner did not want them); its one write is his stop, tightening only: to the entry at `WATCH_BE_PCT`=3 % in his favour and from `WATCH_KEEP_FROM_PCT`=6 % keeping `WATCH_KEEP_PCT`=50 % of the gain (owner, 2026-12-07); and it scales into his winners: each further `WATCH_PYRAMID_STEP_PCT`=4 % his way it adds `WATCH_PYRAMID_SHARE`=0.75 (owner chose 75 %) of the most that keeps liquidation `WATCH_PYRAMID_LIQ_PCT`=5 % away, at most `WATCH_PYRAMID_MAX`=4 times (owner, 2026-12-07; 5 % and 3 before), adding only once the price has bounced `WATCH_PYRAMID_RETRACE_PCT`=1.5 % off the new extreme (owner, 2026-12-08), moving the stop so it keeps half of the gain made before the add (state in `pyramid-state.txt`); it opens no new trade, closes nothing, leaves his TP alone and skips leverage, wallet moves and risk, so his manual trades are safe. Set false (and `PAUSE_ENTRIES=false`) to trade again. `PAUSE_ENTRIES=true` (owner, 2026-12-07 morning, when the bot had stopped out his manual trade; false earlier 2026-12-07; true 2026-12-06 to 12-07; false 2026-12-05 morning to 12-06, true 2026-12-04 night to 12-05; `true` stops new positions, open ones are still managed).
`LOCK_RSI=15`, `LOCK_PCT=50` (owner, 2026-11-21): daily RSI under 15 on a short (over 85 on a
long) with the trade in profit sells half once; remembered in `/var/lib/tempest/lock-state.txt`.
`ENTRY_RSI_1H=25` (owner, 2026-11-21): no short while the last closed hour's RSI(14) is under 25,
no long while it is over 75.
`LEVERAGE=30` in settings.env (owner, 2026-12-10; 50 from 2026-12-07; wins over bot.env's 20). `RISK_PER_TRADE_PCT=40` (2026-12-10, owner left the choice; 60 from 2026-12-07, 40 before) with `RISK_STEPS=1000:35,2500:30,5000:25,10000:20` (owner, 2026-11-21: lower risk
as the futures equity grows; 30 from 2026-11-14 evening, 20 earlier that day; was 80, which the margin cap held
at about 58 % of equity per stop).

Profit withdrawal and top-up are code but off: `SKIM_ABOVE_USDC`,
`SKIM_KEEP_USDC`, `SKIM_ASSET`, `SKIM_TO`, `SKIM_BUY`, `TOPUP_BELOW_USDC`, `TOPUP_TO_USDC` (`src/wallet.rs`;
details in `deploy/hetzner/README.md`). They need "Enable Spot & Margin Trading"
and "Permit Universal Transfer" on the key. The account is EEA credits mode, but
the collateral has been USDC since 2026-11-16 and a USDC skim worked on the real
account, so `SKIM_ASSET` stays blank (BNB collateral earlier: BNFCR profit is not
transferable, so the skim took BNB and sold it with `SKIM_TO=USDC`).
**Half out** (owner, 2026-11-16, off by default): `SKIM_STAKE_USDC` (start base),
`SKIM_STEP_USDC` (gain that triggers), `SKIM_SHARE_PCT` (share of the gain taken
out, 1-100). At equity >= base + step on a flat account, share % of
`equity - base` goes to spot and the base becomes the equity left; it never falls
and is kept in `wallet-state.json` (a new stake restarts it). It clashes with
`SKIM_ABOVE_USDC`/`SKIM_KEEP_USDC` (skim off). On since 2026-11-16 in
`settings.env`: 350 / 100 / 50 (owner, 2026-12-05 after taking 150 out by hand; BNFCR must be swapped to BNB first, Futures > Swap with To=BNB; 200 / 100 / 50 from 2026-11-21). A manual deposit counts as gain; do not
combine with `TOPUP_*`.

In `/etc/tempest/bot.env` on the server: `MARKET=futures`,
`STRATEGY=breakout`, `POLL_INTERVAL_SECONDS=300`, `LEVERAGE=20` (overridden by settings.env),
`DAILY_DRAWDOWN_PCT=50`, secrets. Futures account ~66 USDC (2026-12-10).
Binance key `jmy1…` is IP-restricted to the server, futures on, withdrawals
off.

## Code map

- `src/futures.rs`: the live futures loop (positions and orders read from the
  exchange each cycle; `Owned` = the positions the bot opened, `watch_services` =
  what the owner's manual positions get; stop, plus a 2R target unless the trailing stop is on,
  as Algo Orders; rate-limit back-off).
- `src/exchange/binance_futures.rs`: Binance futures REST adapter.
- `src/wallet.rs`, `src/exchange/binance_wallet.rs`: skim to spot and top-up
  from spot (universal transfer), off by default.
- `src/strategies.rs`, `src/strategy.rs`: strategies and their short mirrors.
- `src/lab.rs`, `src/archive.rs`: backtest lab (`MODE=lab LAB_MARKET=futures`,
  data from data.binance.vision; `LAB_END_DAYS_AGO` for older periods).
- `src/meme.rs`: meme-coin paper test (`MODE=memepaper`, container `meme`,
  2026-11-10 for 14 days): DexScreener + RugCheck every 5 min, fixed rules,
  no money. Output in `/var/lib/tempest/meme`, copied to diablo `meme/`.
  Plan: playbook `agents/trading/meme-paper-plan.md`.
- Spot mode (`src/main.rs`, `executor.rs`) is the original bot, unused now.

## What the lab showed

Out of sample, only `breakout` on 1d trend / 4h signal across ten coins held
up (+0.24%/trade, PF 1.45), and only in trending or falling markets; it lost
in 2023-24. Everything on 15m or faster lost to fees. The owner ran 5m
signals for a while (fees took ~4% of the account per trade) and moved to
1d/4h on 2026-11-07.

## Rules

- Never print or commit API keys, secrets or tokens. `diablo` is private
  because it holds trades and equity; `tempest` is public.
- Commits: no model names in messages.
