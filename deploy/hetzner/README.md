# Running Tempest on a Hetzner server

Why: Railway's outbound IPs are shared with other customers, and their traffic
got the bot rate-limited and then banned by Binance for eight hours
(2–3 Nov 2026). A small VPS has an IP of its own. One server runs both the
futures bot (always on) and the nightly lab (cron, 01:17 UTC).

What is where on the server:

| Path | What |
|---|---|
| `/opt/tempest` | This repo, kept at `origin/master` |
| `/etc/tempest/bot.env`, `lab.env` | Settings and secrets (mode 600, never in git) |
| `/var/lib/tempest/bot/risk-state.json` | Today's drawdown baseline and halt, kept across restarts. Delete it and run `deploy.sh --force` to lift a halt by hand |
| `tempest-deploy.timer` | Every 5 min: if master moved, rebuild and restart the bot |
| `/etc/cron.d/tempest-lab` | Nightly lab, output in `/var/log/tempest/lab-YYYY-MM-DD.log` |

Every push to master goes live within about 5 minutes (plus the build, a few
minutes). A failed build leaves the running bot untouched and is retried.

## Run your own copy (fork)

This repo runs one person's account. To trade your own, run your own copy;
never push to this repo: every push to its master goes live on its owner's
server.

1. **Fork** this repo on GitHub and work only in your fork. Check
   `deploy/hetzner/settings.env` there: it holds the original owner's pairs
   and risk settings and wins over `bot.env`, so set your own.
2. **Server:** create one as in step 1 below, then run the setup from your
   fork, pointed at your fork (otherwise the server follows the original):

   ```bash
   curl -fsSL https://raw.githubusercontent.com/<you>/tempest/master/deploy/hetzner/setup.sh \
     | TEMPEST_REPO=https://github.com/<you>/tempest.git bash
   ```
3. **Binance:** your own API key, restricted to your server's IP, futures on,
   withdrawals off (step 3).
4. **Telegram:** your own bot via @BotFather; put its token and your chat id
   in `bot.env` (step 4).
5. **Status (optional):** create your own *private* repo, add to `bot.env`
   `STATUS_REPO=git@github.com:<you>/<repo>.git` and
   `STATUS_EMAIL=<your GitHub email>`, and add the deploy key to that repo
   (see "Status reports" below).

## 1. Create the server

Hetzner Cloud → new server:
- **Location:** an EU location such as Falkenstein, Nuremberg or Helsinki.
  Binance refuses futures from restricted locations; the setup script tests
  this and warns if the server's location is refused.
- **Image:** Ubuntu 24.04. **Type:** CX22 (2 vCPU, 4 GB), about €4–5/month.
- **SSH key:** add yours. No password login is set up.

## 2. Run the setup

```bash
ssh root@<server-ip>
curl -fsSL https://raw.githubusercontent.com/tintun2602/tempest/master/deploy/hetzner/setup.sh | bash
```

It installs Docker, a firewall (SSH only), automatic security updates and
2 GB swap, clones the repo, and prints the server's IP at the end.

## 3. Binance: allow the new IP

Binance → API Management → your key → edit IP restriction → add the server's
IP. Keep the Railway IPs until the move is done, then remove them.

## 4. Fill in the settings

```bash
nano /etc/tempest/bot.env
```

Copy every value from Railway → tempest-bot → Variables, including the keys
and the Telegram token. `lab.env` is already filled in; adjust it only if the
lab should test something else.

## 5. Switch over

Only one bot may run at a time, or both will trade the same account.

1. **Railway:** stop tempest-bot (Settings → remove the deployment, or scale
   to 0). Also stop tempest-lab's cron.
2. **Server:**
   ```bash
   /opt/tempest/deploy/hetzner/deploy.sh --force
   systemctl enable --now tempest-deploy.timer
   docker compose -f /opt/tempest/deploy/hetzner/docker-compose.yml logs -f bot
   ```
   The first build takes a few minutes. Telegram gets the usual
   "Tempest futures started" message. Open positions carry over: the bot reads
   them from Binance.

When it has run cleanly for a day, cancel Railway Pro and remove the Railway
IPs from the Binance key.

## FreqAI (optional, live)

[Freqtrade](https://www.freqtrade.io) with FreqAI: a LightGBM model retrained
every 6 hours on 60 days of 1h candles, trading long and short on its own
pairs (SUI, ENA, AAVE, NEAR). Settings are in `freqai/config.json`, the
strategy in `freqai/strategies/TempestFreqAI.py`.

- **It trades real money** (`dry_run: false`), from the same futures wallet
  as Tempest: 20 USDC per trade at 3x, at most 2 trades, stop on Binance at a
  5% price move. Its losses count toward Tempest's daily drawdown halt.
- **Never give it Tempest's pairs.** Tempest adopts any position on its own
  10 pairs and would manage, or close, FreqAI's trades.
- It is built on Freqtrade's example strategy, which its authors call a
  showcase rather than a production strategy, and it has not been
  backtested here.

To turn it on:

```bash
cp /opt/tempest/deploy/hetzner/freqai-secrets.example.json /etc/tempest/freqai-secrets.json
nano /etc/tempest/freqai-secrets.json   # Binance key/secret, Telegram token/chat
chown 1000:1000 /etc/tempest/freqai-secrets.json && chmod 600 /etc/tempest/freqai-secrets.json
/opt/tempest/deploy/hetzner/deploy.sh --force
```

The first start downloads history and trains before it trades (several
minutes). Telegram then gets Freqtrade's own messages, and `/status`,
`/profit` and `/stop` work in the chat. To turn it off:
`docker compose -f /opt/tempest/deploy/hetzner/docker-compose.yml --profile freqai stop freqai`
and remove the secrets file so deploys do not start it again.

## Changing the server from git

`deploy.sh` runs `apply.sh` on every deploy, so server-side setup that
changes over time (cron jobs and the like) lives in the repo and reaches the
server by pushing to master. Secrets stay in `/etc/tempest` and are changed on
the server itself.

## Status reports (server → GitHub)

`status/report.sh` pushes `status.md` to a private repo (`STATUS_REPO` in
`bot.env`; without it [tintun2602/diablo](https://github.com/tintun2602/diablo)) every hour and a
minute after every deploy: bot state, deployed commit, trades and errors
from the bot's log, and the settings without keys, secrets or tokens (and
anything key-shaped is blanked). It needs a deploy key once:

```bash
ssh-keygen -t ed25519 -N "" -C "tempest-server -> diablo" -f /root/.ssh/diablo_deploy
cat /root/.ssh/diablo_deploy.pub
```

Add the printed line on GitHub: your status repo → Settings → Deploy keys → Add deploy
key, tick **Allow write access**. Then `/opt/tempest/deploy/hetzner/status/report.sh`
(or wait for the hour). Log: `/var/log/tempest/status.log`.

## Profit withdrawal and top-up (off until set)

The bot can move USDC between the futures and spot wallets itself. Both are
off until the numbers are set in `/etc/tempest/bot.env` (or `settings.env`),
and both need two extra permissions on the Binance API key: **Enable Spot &
Margin Trading** and **Permit Universal Transfer** (withdrawals stay off; the
key stays IP-restricted to this server).

| Setting | Meaning |
|---|---|
| `SKIM_ABOVE_USDC` | Skim when futures equity is above this, and no position or resting order exists. |
| `SKIM_KEEP_USDC` | What stays in futures after a skim (default 0). The bot moves `available - keep`, in whole cents, at least 5 USDC, never more than available. |
| `SKIM_ASSET` | What leaves futures: `USDC` (default) or the collateral the account holds, `BNB`, `BTC` or `ETH` (the only ones Binance lets out of a credits-mode wallet besides USDC). For a non-USDC asset the bot prices it fresh against USDC, takes 98 % of the excess (so haircut and rounding never leave equity under the keep amount), never more than the wallet holds, and books the transfer at what equity actually fell by. |
| `SKIM_TO` | `USDC`: sell a non-USDC skim in spot (`<ASSET>USDC` market sell, rounded to the step, held to the minimum order). A sale that cannot be made leaves the asset in spot. |
| `SKIM_BUY` | Optional, e.g. `BNB:50,ETH:50`: percent of the skimmed amount spent on `<COIN>USDC` spot market buys (`quoteOrderQty`). Empty keeps USDC. A share under the symbol's minimum order, or a refused buy, stays as USDC; the withdrawal is not undone. |
| `SKIM_STAKE_USDC` | Half-out mode: the stake the account starts from (the first base), e.g. `210`. |
| `SKIM_STEP_USDC` | Half-out mode: the gain over the base that triggers a withdrawal, e.g. `150`. |
| `SKIM_SHARE_PCT` | Half-out mode: percent of that gain taken out, 1 to 100 (blank is 50), e.g. `50`. |
| `TOPUP_BELOW_USDC` | Top up when futures equity is below this. |
| `TOPUP_TO_USDC` | Fill up to this equity from USDC already in spot. Never sells coins. |
| `SPOT_BASE_URL` | Spot and `/sapi` host, default `https://api.binance.com`. |

Contradicting settings (keep not below the threshold, top-up target not above
its threshold, a top-up that lands above the skim line) switch the feature off
with a warning in the log. Transfers are recorded in `risk-state.json` as cash
flows, so they never count as day profit or loss against `DAILY_DRAWDOWN_PCT`.
A cycle that moves money ends there; entries resume next cycle. A key without
the permission gives one Telegram message and the feature is off until the next
UTC day; other failures retry after an hour. Moves are logged and sent to
Telegram with amounts and the new balance.

### Half out (`SKIM_STAKE_USDC`, `SKIM_STEP_USDC`, `SKIM_SHARE_PCT`)

A second skim mode (owner, 2026-11-16), off until stake and step are set. The
bot keeps a `base`, starting at `SKIM_STAKE_USDC`. When futures equity is at
least `base + SKIM_STEP_USDC`, the account is flat (no position, no resting
order anywhere) and no cooldown runs, it moves `SKIM_SHARE_PCT` % of
`equity - base` to spot (whole cents, at least 5 USDC, never more than
available), then sets `base` to the equity that stays. Example, 210 / 150 / 50:
equity 362 takes out 76.00, the base becomes 286 and the next withdrawal is at
436. The base never falls: if the account drops to 150, the next withdrawal is
still at `base + step`.

- The base is kept in `wallet-state.json` (`half_out`) with the settings it was
  counted from. Changing `SKIM_STAKE_USDC` starts the base over from the new
  value; changing only step or share leaves it. A missing or corrupt file
  starts from `SKIM_STAKE_USDC` (logged).
- The transfer path is the ordinary skim: same checks, `SKIM_ASSET`, `SKIM_TO`
  and `SKIM_BUY`, a lost reply confirmed from the account (base moves only if
  equity actually fell), and the cash-flow booking against
  `DAILY_DRAWDOWN_PCT`. The new base is the equity measured after the transfer
  (the nominal amount if the reading looks wrong).
- Invalid values (stake or step 0, negative or not a number, share outside
  1 to 100), stake without step (or the reverse), or any of it together with
  `SKIM_ABOVE_USDC` / `SKIM_KEEP_USDC` switch the skim off with a warning.
  Top-up is separate and unchanged.
- Start-up logs and tells the owner the base and the next withdrawal level.
- The base only knows the bot's own withdrawals. A manual deposit looks like
  gain (with equity 203, a deposit of 200 takes out 96.50 on the next flat
  cycle); a manual withdrawal does not lower the base, so the next withdrawal
  comes later. Changing `SKIM_STAKE_USDC` to another number restarts the base.
- Do not combine with `TOPUP_*`: a top-up level above the base would refill
  what the half-out just took out, once an hour.
- The withdrawal message reads: `Took out 76.00 USDC (50 % of 152.00 earned
  above the 210.00 stake) to spot; stake is now 286.00, next withdrawal at
  436.00`.

For 210 / 150 / 50 put in `settings.env` (or `bot.env`), nothing else skim
related:

```
SKIM_STAKE_USDC=210
SKIM_STEP_USDC=150
SKIM_SHARE_PCT=50
```

### EEA credits-mode account (BNB as collateral)

Since 2026-11-16 the collateral is USDC, not BNB, and a skim of USDC worked on
the real account (6.97 USDC moved), so `SKIM_ASSET` stays blank (USDC). The rest
of this section applies only if BNB collateral is used again.

Profit is booked in BNFCR, which cannot be transferred or withdrawn; only BTC,
ETH, BNB and USDC can leave the futures wallet. So with BNB as collateral the
bot takes the excess out as BNB, not as the BNFCR profit: the profit stays as
BNFCR margin and equity falls back towards `SKIM_KEEP_USDC`. Example for a
200 stake: `SKIM_ABOVE_USDC=205 SKIM_KEEP_USDC=200 SKIM_ASSET=BNB SKIM_TO=USDC`.
If the excess is larger than the BNB held, only the BNB leaves.

What this means in practice:
- BNB is sold every time the value of collateral plus BNFCR goes above the
  limit, also when the only reason is that the BNB price rose. The bot never
  buys BNB back, so over time the BNB collateral shrinks and BNFCR margin takes
  its place.
- A move needs a flat account: no open position and no open order of any kind
  anywhere on the account (checked with `/fapi/v1/openOrders` and
  `/fapi/v1/openAlgoOrders` without a symbol, weight 40 each, only asked when a
  withdrawal is due), so a manual limit order on another pair blocks it too.
- After a move the bot waits an hour before the next, so a late balance update
  cannot cause a second transfer.
- Broken readings (NaN, zero or negative price or equity) never turn into a
  transfer.
- If a transfer's answer is lost (timeout), the bot reads the account again; if
  equity fell by about the amount it counts the transfer as done, otherwise as
  failed. A transfer that lands late after that is not recorded as a cash flow
  (it shows as a loss for the day against `DAILY_DRAWDOWN_PCT`).
- Collateral moved to spot and not yet sold (a failed or too-small sale, or a
  restart) is kept in `wallet-state.json` next to `risk-state.json`. It is sold
  on a later cycle (retried at most hourly), never more than the bot itself
  moved, and the owner is told once that something stands unsold. A sale rounds
  down to the spot step; the dust is not sold.
- Transfers in BNB are not counted from Binance's transfer history (only
  dollar assets are); the bot's own record of the move is used, with the
  warning logged once per transfer.

Try it with a small amount first (see the PR for the plan).

## The initial stop and the entry price (`STOP_ATR`)

`STOP_ATR` is how far the initial stop of a new entry sits from the price, in
daily (trend-interval) ATRs, for the `breakout` and `mean_reversion`
strategies. Unset, or anything that is not a finite number from 0.2 to 3.0, it
is 1.5, and the bot warns at startup when a value was set but rejected. The
position is sized so that the stop costs `RISK_PER_TRADE` of the equity, so a
tighter stop buys a bigger position for the same risk (and a loss in a
quieter market stops it out sooner). Set it in `settings.env`; the startup
log line `Initial stop ... x trend ATR` shows the value in force.

Whatever the value, an entry is planned from the live price, not from the
close of the last closed signal candle:

- the stop distance is the one the strategy planned (`STOP_ATR` x ATR, or the
  swing for `trend_pullback`), laid out from the close of the newest 1-minute
  candle, and the size is calculated at that price;
- no live 1-minute price (failed call, no candle, a value that is not a
  positive number, or a newest 1-minute candle that opened more than 3
  minutes ago) means no entry this cycle; the next cycle tries again;
- when the live price is a full stop distance or more away from the signal
  candle's close, in either direction, the signal is dropped («signal no
  longer near its close») instead of entering with a stop that is already
  passed or a move that has already run.

A position of the bot's own found without a stop gets an emergency stop at
`STOP_ATR` x ATR from the mark (2 % without an ATR), never farther than 80 %
of the way to its liquidation price.

The bot no longer changes leverage at startup, on any pair. It sets its
`LEVERAGE` right before its own entry, so a pair where the owner only has
resting orders keeps the leverage he chose.

## One look per closed candle (`entry-candles.txt`)

As in the lab, a pair is looked at for an entry once per closed signal
candle. The state file `entry-candles.txt` (in the state directory, one line
`SYMBOL close_time_ms` per pair, never cleared when a pair goes flat) holds
the newest candle already used up. A candle is used up when the bot holds its
own position on the pair while that candle is the last closed one, or when the
bot sends an entry order on it. A flat pair makes no entry on a candle that is
used up, so a stop-out (or a break-even stop) cannot re-enter on the same
candle, and none on a candle that closed more than 30 minutes ago
(`ENTRY_FRESH_MS`: slack for a few missed 5-minute polls, but under an hour,
so the 1h RSI gate cannot change inside it), so a restart or a slot that
opens hours later does not enter on a stale signal. If the file cannot be
written the entry is not made, the ownership record is taken back and one
Telegram alert is sent. The owner's own positions never write it.

Two consequences. A full slot, a pause or a halt that clears within the 30
minutes still lets the entry through, late by at most 30 minutes; after that
the signal is gone. And an entry order that the exchange refuses, or that is
undone because no stop could be placed, still uses the candle up: it is not
retried on the same candle, the next candle gets its own look.

## Day to day

| Task | Command |
|---|---|
| Bot logs | `docker compose -f /opt/tempest/deploy/hetzner/docker-compose.yml logs -f --tail 200 bot` |
| FreqAI logs | `tail -f /var/lib/tempest/freqai/logs/freqtrade.log` |
| Last deploys | `journalctl -u tempest-deploy --since today` |
| Change a setting | pairs, max positions and intervals: `deploy/hetzner/settings.env` in git (push to master); the rest: edit `/etc/tempest/bot.env`, then `deploy.sh --force` |
| Stop trading now | `docker compose -f /opt/tempest/deploy/hetzner/docker-compose.yml stop bot` (stops on Binance stay) |
| Close everything | set `FORCE_CLOSE=true` in `bot.env`, `deploy.sh --force` |
| Last lab report | `grep LAB_REPORT /var/log/tempest/lab-$(date +%F).log` |
| Pause auto-deploy | `systemctl stop tempest-deploy.timer` |
