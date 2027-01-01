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
`TRADING_PAIRS` = BTC, ETH, BNB, XRP, SOL, DOGE, ADA (2026-12-13, after the owner's «jeg vil trade oftere … finn på
bedre forslag og deploy»; BTC, ETH, BNB, XRP only from 2026-11-14 evening by the owner's choice; the lab's ten pairs
before that), `MAX_OPEN_POSITIONS=3` (2026-12-13, same request; 2 from 2026-12-07, 3 from 2026-11-20),
`TREND_INTERVAL=1d`, `SIGNAL_INTERVAL=5m` with `POLL_INTERVAL_SECONDS=60` (owner, 2026-12-14 evening: «Let's trade in a
5-minute window. Okay.», «Ja» when asked whether he meant the bot; 4h from 2026-11-07 and the only setting with an edge
in the lab). On 5-minute candles the channel is 8 hours, the stop and trend filter are still daily, and a trade mostly
ends on the 10-bar exit after an hour or two: about 280 trades a month, each losing 0.03 R on average after costs, the
account gone within a month in about 93 of 100 simulated paths at 30 % risk (see «Fast candles» under «What the lab
showed»). He was told once with those numbers; «4t» from him means `SIGNAL_INTERVAL=4h` and no `POLL_INTERVAL_SECONDS`
line. Each position
gets at most a third of the margin (equity / MAX_OPEN_POSITIONS).
`BREAKEVEN_ROI_PCT=125`: at +125 % on margin (2.5 % at 50x) the stop moves to the entry
(2026-12-17 with 50x; 75 at 30x from 2026-12-10, owner; 125 at 50x from 2026-12-07; 50 at 20x from 2026-12-05 after a lab test beat 100 in every large period; 100 from 2026-11-10; a stop already at or past the entry is left alone).
`KEEP_PROFIT_PCT=15`, `KEEP_FROM_ROI_PCT=125` (125 = 2.5 % at 50x from 2026-12-17; 2026-12-10, HQ under the owner's «gjør det du må, målet er 1000 dollar»; 50 from 2026-12-05, owner's «bygg 50%»; 75 = 2.5 % at 30x): from that ROI the stop keeps 15 % of the gain
at the mark (tightening only, so 15 % of the best gain seen at the 5-minute polls). Half choked the winners; see «What the lab showed».
`TRAILING_STOP_ATR=2` (owner, 2026-11-20; 3 from 2026-11-19): no fixed target; the stop trails the
mark at 2 x the trend ATR, tightening only, moved at most every 0.1 ATR.
**Whose position (2026-12-10):** the bot manages only positions it opened itself, remembered as
`SYMBOL LONG|SHORT QTY` in `/var/lib/tempest/owned-positions.txt` (on the host
`/var/lib/tempest/bot/`; written just before the entry order with the order's quantity, cleared when
the pair is flat again; if it cannot be written the bot does not enter and says so once on Telegram).
Any other position on the trading pairs is the owner's manual trade, and so is one on the recorded
side that is bigger than the bot opened (he added to it or re-opened it: the record is dropped, he is
told once on Telegram, the stop stays). The trading loop never touches the owner's positions (no
stop, no exit, no cancel, no leverage change at startup, and orders resting on a flat pair without a
record are left alone); they still count toward `MAX_OPEN_POSITIONS` and get the watch services
below (Telegram status, stop guard, pyramid). The status of a position is one line, coin, side and result in USDC and %, plus a ⚠️ line only for no stop, a stop
near or covering part, or liquidation near (owner, 2027-01-01: «Jeg vil bare se hvor mye jeg har tjent. For mye tekst»). After its own position is gone the bot cancels only
what is certainly its own: close-position stop/target orders on that position's closing side, one by
one, never plain or sized orders (`cancel_own_leftovers`); `FORCE_CLOSE=true` still closes and
cancels everything. The bot's own positions get the Telegram status too, without the
new/closed/SL/TP messages it already sends itself; a stop-out is announced by the status. A partial
close by hand leaves the rest the bot's. Left open: a manual trade no bigger than the bot's own,
opened on the same pair and side within one poll after the bot's position closed, is taken for the
bot's. First deployed on a flat account, so nothing needed migrating; a position without a record is
always treated as the owner's.
**`PAUSE_ENTRIES=true` since 2026-12-31 (owner: «Stopp botten»): no new bot positions; `false` trades again.** `WATCH_ONLY=false` and `PAUSE_ENTRIES=false` (owner, 2026-12-10, «test og trade i vei»: the bot trades its own signals again; his manual trades had taken futures from ~950 to 66). Watch mode, `WATCH_ONLY=true` (owner, 2026-12-07 to 12-10): the bot only watches; on Telegram it sends the status of his own open positions (every `WATCH_STATUS_MIN`=60 minutes, on events: opened, closed, SL/TP changed, a 1 % move, on open/close, and a warning within 1 % of SL or 2 % of liquidation), signal alerts only with `WATCH_SIGNALS=true` (owner did not want them); its one write is his stop, tightening only: to the entry at `WATCH_BE_PCT`=3 % in his favour and from `WATCH_KEEP_FROM_PCT`=6 % keeping `WATCH_KEEP_PCT`=50 % of the gain (owner, 2026-12-07); and it scales into his winners: each further `WATCH_PYRAMID_STEP_PCT`=4 % his way it adds `WATCH_PYRAMID_SHARE`=0.75 (owner chose 75 %) of the most that keeps liquidation `WATCH_PYRAMID_LIQ_PCT`=5 % away, at most `WATCH_PYRAMID_MAX`=4 times (owner, 2026-12-07; 5 % and 3 before), adding only once the price has bounced `WATCH_PYRAMID_RETRACE_PCT`=1.5 % off the new extreme (owner, 2026-12-08), moving the stop so it keeps half of the gain made before the add (state in `pyramid-state.txt`); it opens no new trade, closes nothing, leaves his TP alone and skips leverage, wallet moves and risk, so his manual trades are safe. Set false (and `PAUSE_ENTRIES=false`) to trade again. `PAUSE_ENTRIES=true` (owner, 2026-12-07 morning, when the bot had stopped out his manual trade; false earlier 2026-12-07; true 2026-12-06 to 12-07; false 2026-12-05 morning to 12-06, true 2026-12-04 night to 12-05; `true` stops new positions, open ones are still managed).
**Scaling into the bot's own winners: OFF since 2026-12-14 evening (`PYRAMID_PARTS=1`).** Built that day for the
owner's «10x kontoen … når botten først treffer vil jeg kapitalisere så mye som mulig» and live for about three hours
without a trade; turned off by Gamma because the lab numbers behind it came from 4h bars and do not hold when the
price path is replayed on 5-minute candles (see «Stop cadence» under «What the lab showed»): the adds then lose. The
owner was told and can turn it back on (`PYRAMID_PARTS=3`). How it works when on, with `PYRAMID_STEP_ATR=0.5`,
`PYRAMID_KEEP_PCT=50`, `PYRAMID_MAX_X=10`: the entry is
as before (about 3x the account at 30 % risk); each further half daily ATR (the ATR at entry) beyond the first fill the
bot adds an equal notional part, three parts in all (about 9-10x, capped at 10x the equity per position, nothing caps
the total across positions), and on every add the stop moves so that half of the gain made before the add is kept
(tightening only, retried until placed). No add while paused or halted, after the lock has sold, without candles, or
when the position is not exactly the one the state describes (`/var/lib/tempest/own-pyramid.txt`: first fill, ATR,
adds done, held quantity and entry, pending stop); the ownership record follows the position after each fill, so the
owner's own add still hands the position over. Ten times the account from the first order is not possible: the stop
would lie behind liquidation. Unset or 1 turns it off. Separate from the watch pyramid for the owner's positions.
**Initial stop and entry (2026-12-14):** `STOP_ATR` is unset, so the initial stop stays 1.5 x the daily ATR (about
10 % now) and the first position about 3x the account (margin about 5 USDC at 54). The owner asked for a far bigger
first margin («hvorfor er margin bare 5? Kunne vært 30 dollar eller mer også»); the lab said no at every stop width
(see «What the lab showed»), so it was not set, and he was told he can still have it with one word. An entry is sized
and stopped from the live price (the newest 1-minute candle, opened within the last 3 minutes) with the planned stop
distance, skipped when that price
is a full stop distance or more from the signal candle's close, and made only within 30 minutes of that candle's close
and once per candle and pair (`/var/lib/tempest/entry-candles.txt`; holding the bot's own position while a candle is
the last closed one uses it up; so does an entry order that is refused or undone). That is how the lab enters: no
second entry on the same candle after a stop-out, no entry hours late when the 1h gate opens, none on a stale candle
after a restart. Still different from the lab: a slot, pause or halt that clears within the 30 minutes lets the entry
through, the fill is at the price up to 30 minutes after the close, and a stop-out in the minutes between a candle's
close and the next poll leaves that candle open for an entry. Startup no longer sets leverage
on any pair (only the bot's own entry does); a stop still pending after an add is retried every cycle whatever is
paused, halted or locked; the emergency stop for a bot position found without one is `STOP_ATR` x ATR from the mark
and never more than 80 % of the way to liquidation.
`LOCK_RSI=15`, `LOCK_PCT=50` (owner, 2026-11-21): daily RSI under 15 on a short (over 85 on a
long) with the trade in profit sells half once; remembered in `/var/lib/tempest/lock-state.txt`.
`ENTRY_RSI_1H=25` (owner, 2026-11-21): no short while the last closed hour's RSI(14) is under 25,
no long while it is over 75.
`MAX_SPREAD_BPS=20` (Gamma, 2026-12-21, after the owner's «Alright» to a liquidity stop): just before an entry the
bot reads the best bid and ask (`/fapi/v1/ticker/bookTicker`) and skips the entry while the spread is over 20 bps or
the book is unreadable or the call fails; the candle is not used up, so a later poll in the 30 minutes can still
enter. Each entry logs its spread. Unset or 0 = off.
`LEVERAGE=50` in settings.env (owner, 2026-12-17: «Jeg vil fortsatt ha 50x»; it sets only the margin locked, not the size; 30 from 2026-12-10, owner; 50 from 2026-12-07; wins over bot.env's 20). `RISK_PER_TRADE_PCT=50` at every account size (owner, 2026-12-15: «50% lets fucking gooo», told once that two stops together take the whole account; 30 from 2026-12-14: «Øk risiko. Når botten først treffer så treffer den godt»; 30 is where the simulation's chance of 1000 within 12 months peaks, 26 % with 49 % losing the account, against 20 % and 23 % at 20 % risk; three stops together cost 90 %. 20 from 2026-12-10, the floor the owner named on 2026-11-14; 40 earlier that day, 60 from 2026-12-07, 40 before). `RISK_STEPS` is blank: the owner's steps from 2026-11-21 (`1000:35,2500:30,5000:25,10000:20`, lower risk
as the futures equity grows) would now raise the risk above 1000 USDC, so they wait for new numbers from him (30 from 2026-11-14 evening, 20 earlier that day; was 80, which the margin cap held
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
`DAILY_DRAWDOWN_PCT=50`, secrets. Futures account ~54 USDC (2026-12-13).
Binance key `jmy1…` is IP-restricted to the server, futures on, withdrawals
off.

## Code map

- `src/futures.rs`: the live futures loop (positions and orders read from the
  exchange each cycle; `Owned` = the positions the bot opened, `own_pyramid_*` = scaling into them, `entry_candle_use` = one entry look per
  closed signal candle, `watch_services` =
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
1d/4h on 2026-11-07. He went back to 5m signals on 2026-12-14 by his own choice
(«Fast candles» below).

**Six years with the live rules (2026-12-10; lab trades 2020-12 to 2026-12 on
USDT perps, R = result in units of the risk at the stop, costs and funding
included):**
- The keep rule's share decides the edge. On the four live pairs: no keep
  +0.16 R a trade (346 trades, +56 R, 32 % winners, up to 18 losses in a
  row); keep 10-20 % from +2.5 % the same total with 61-65 % winners and
  streaks of 8-9; keep 25-33 % +50 R; 40 % +44 R; 45 % +36 R; half (live
  2026-12-05 to 12-10) +26 R, not distinguishable from zero, shorts +0.00 R.
- Ten pairs dilute it (no keep: +0.07 R a trade on ten against +0.16 on
  four; LTC, LINK and AVAX carry nothing). 1h signals, channels shorter than
  12 days, and filters on open interest, long/short ratios, taker flow and
  funding were all tested and rejected; a pause around FOMC/CPI is unproven.
- From 65 USDC toward 1000 in 24 months (two slots, month-block bootstrap of
  those trades): keep 15 % at 20 % risk reaches it in about 26 % of the paths
  and loses the account in 19 %; at 40 % risk 24 % and 70 %; half kept at
  40 % risk 14 % and 81 %. Replayed in the real order of history almost no
  24-month start reaches 1000 at any setting, so read the 26 % as a ceiling.
- More trades (2026-12-13, same lab, keep 15 %): per pair the edge is BNB
  +0.24 R, DOGE +0.22, BTC +0.19, ETH +0.18, SOL +0.12, XRP +0.04, ADA +0.03,
  AVAX -0.02, LINK -0.03, LTC -0.09. The seven live pairs give 9.2 signals a
  month (7.7 taken with three slots) at +0.14 R, PF 1.68, +15 R a year; all
  ten give 13.8 a month at +0.08 R. Shorter channels (72 to 12 bars), no 1h
  gate, and 2h signals raise the count but cut the edge per trade (ruin at
  20 % risk goes from about 30 % to 50-70 %); every 1h variant lost. The
  channel length is a setting on the branch `more-trades` (`BREAKOUT_BARS`,
  not in master) if the owner still wants more.
- Scaling into winners (2026-12-14, same lab, seven pairs, R in units of
  the entry risk): three equal parts, an add each 0.5 ATR, the stop keeping
  half of the gain made before the add: +156 R against +92 without adds, PF
  1.90 against 1.68, worst trade -1.1 R in both; 62 % of the trades get an
  add and about three of four adds are stopped within one 4h bar, most with
  a small gain. Steps of 1 and 1.5 ATR add nothing; adds with the stop left
  alone or moved only to the first fill make more R but ruin the account
  far more often; the share kept is flat from 25 to 50 % and worse at 67 %.
  Toward 1000 at 30 % risk and three slots: 37-38 % within 12 months against
  27 %, ruin 50-51 % against 47 % (24 months: 43-44 % and 55-56 % against 37 %
  and 57 %); in the 2023-26 months alone no gain.
  The result leans on what happens inside the add's 4h bar, and it did not
  survive: all of this is the lab on 4h bars, where the add's stop acts from
  the next bar. See «Stop cadence» below; the adds were turned off the same
  evening.
- Initial stop width (2026-12-14, same lab, seven pairs; k x the daily ATR,
  R in units of each variant's own risk): a tighter stop raises the edge per
  unit of risk (avg +0.14 R at k=1.5, +0.21 at 1.0, +0.24 at 0.5; PF 1.68,
  1.73, 1.48) but ends far more trades at the full stop (8 %, 22 %, 45 %) and
  loses the account more often in every cell tested. Toward 1000 within 12
  months at 30 % risk, three slots, on 4h bars, with the adds (goal % / ruin %): k=1.5
  38/50, k=1.0 (first position 5x the account) 25/72, k=0.75 18/81, k=0.5
  (9.5x, the margin cap at 30x and three slots) 6/94; without adds 27/47,
  26/65, 20/77, 11/88. Less risk on a tighter stop (the same position size)
  comes out about the same once the adds are on (k=1.0 at 20 %: 37/46). k=2.0 has the
  lowest ruin (22/34 at 30 %, no adds) and the lowest R. 0.25 % extra
  slippage on stop exits takes the live setting from 44/55 to 30/69 at 24
  months. Own bootstrap reproduced the cells within 4 points.
- Risk level (stop study, 4h bars, no adds): 20 % risk reaches 1000 within
  12 months in 22 % of the paths and loses the account in 21 %, 30 % risk 27
  and 47 %; within 24 months 46/30 against 37/57. 30 % is ahead only inside
  the first year, at twice the ruin. The owner chose 30 % on 2026-12-14
  knowing that.
- Stop cadence (2026-12-14 evening, same lab with the price path inside each
  4h bar replayed on 1h and 5m candles: `LAB_STOP_INTERVAL`, `LAB_RATCHET`,
  `LAB_ADD_STOP`; goal % / ruin % toward 1000 at 30 % risk, three slots,
  within 12 and 24 months). Base rules: moving break-even, keep and trail on
  every 5-minute candle, as the live bot does, gives +81 R, PF 1.60, 25/51
  and 34/62; moving them once per closed 4h candle gives +92 R, PF 1.68,
  27/48 and 37/57 (the 5m replay with moves at the 4h close makes exactly
  the 4h-bar trades, so the 4h result is real for the base rules). Scaling
  into winners does not survive: with the add's stop acting at once, as
  live did, it sits under 1 % from the price, 60 % of the adds are stopped
  within the hour, and the total is +70 R, PF 1.43, 19/66 and 23/75, worse
  than no adds at the same cadence; with the add's stop held to the 4h
  close +123 R but 29/60 and 34/65, still no better than no adds (at 20 %
  risk 29/33 against 22/21 within 12 months, 46/43 against 46/30 within 24).
  So the adds are off; moving the stops once per closed 4h candle was the
  next code change and waits while the owner runs 5m signals. Own bootstrap reproduced the cells within 4 points. Not
  modelled: the poll's mark instead of candle extremes, the 0.1 ATR trail
  step, fills at the poll's mark. Report: `cadence_report.md`.
- Fast candles (2026-12-14 evening, same lab and six years, seven pairs, live
  rules, stops per signal bar; R at the 1.5 x trend-ATR stop, costs 5 + 5 bps
  a fill): no 5m or 15m row has an edge after costs, at full or at half
  costs, in any of the three periods or on either side. 5m signals with the
  daily trend and the 96-bar channel (live since 2026-12-14): 26 900 trades,
  369 a month (280 taken with three slots), 29 % winners, -0.027 R a trade,
  PF 0.60, about zero before costs, median hold 2 hours, 80-96 % of the exits
  on the 10-bar signal exit. Toward ruin (below 12 from 54) at 30 % risk:
  92-94 % of the paths within one month, 100 % within three; at 10 % risk
  7-9 % and 94 %. A 288-bar (24 h) channel halves the trades (-0.025 R, PF
  0.66; 46-49 % and 98 %); 15m signals are the least bad (-0.020 R, PF 0.80;
  27-29 % and 87 %). A 4h or 1h trend with its tighter stop is worse (costs
  0.07-0.14 R a trade against 0.025). Own check on the main windows gave the
  same rows. Report: `fivemin_report.md`.
- Lab use: USDC perpetuals start in 2024, so older windows need the USDT
  symbols; at `LEVERAGE` above about 5 the lab refuses most breakout entries
  (isolated liquidation inside the stop), so run it at 2 with
  `BREAKEVEN_ROI_PCT` scaled to the same price move. Branch `lab-trades`
  (research, not in master): `LAB_TRADES_CSV` dumps every trade,
  `LAB_ARCHIVE_CACHE` caches the downloads, `LAB_KEEP_PCT`/`LAB_KEEP_FROM`
  are the keep rule, `LAB_NO_SIGNAL_EXIT=1` drops the 10-bar exit. `LAB_STOP_ATR` is the
  initial stop, `LAB_PYRAMID_MAXX=f:X:C` the live size caps for adds,
  `LAB_STOP_HOURLY=1` hourly stop management (reports in
  `docs/lab-2026-12-10/`, the last one `stop_report.md`).

## Rules

- Never print or commit API keys, secrets or tokens. `diablo` is private
  because it holds trades and equity; `tempest` is public.
- Commits: no model names in messages.
