# Taker (market-order) 5-minute tactics: backtest report

## Summary

1. RESULT: nothing passes. Of 1560 DEV configurations (plus the F6 time-structure cells) none met the finalist bar (mean net > 0 at 4 bps taker fee, daily t >= 3, >= 5 of 7 pairs, every year positive, neighbours positive). Maximum daily t on DEV = 1.77.
2. Because no finalist exists, `finalists.json` is empty and the TEST period (2024-07-01 to 2026-11-30) was never opened, loaded for a signal, or looked at. No TEST numbers and no one-minute-delay run exist. This is a clean negative, not a skipped step.
3. Most families have strongly negative net means: F2 failed breakout best -9.2 bps, F3 impulse -8.7, F4 BTC lead-lag -6.7, F5 order flow -8.4, F7 vol-regime channel breakout -12.6, own ideas F9 -11.4 (bps per trade, round-trip cost is about 10-12 bps plus 5 bps on stop exits). Not a single positive configuration in any of them.
4. Closest on gross edge: F1 flush reversal, only extreme flushes (>= 6 sigma, taker-sell share >= 60 %, ATR >= 30 bps) bought WITH the daily trend: mean net +10.9 bps, daily t 1.05, 859 trades (0.67 a day), 4 of 7 pairs, not every year positive. Far from t >= 3.
5. Open-interest drop added to the flush (F1-OI, DEV 2022-01 to 2024-06): requiring an OI collapse helps the counter-trend and all-trend flushes (average net over configs, no filter -> OI z <= -3: against trend -10.1 -> -2.1 bps, all -10.2 -> -7.1 bps) and hurts the with-trend flushes (-11.0 -> -14.6 bps). Best cell: price flush >= 6 sigma against the trend with OI change z <= -6 over 6 bars, exit at EMA(36) or 48 bars: +72 bps net on 156 trades (0.17 a day), 6 of 7 pairs, each of 2022/2023/2024 positive, but daily t only 1.74. A lead, not a result: too few events to tell from luck, and found after widening the grid once.
6. F8 cross-section (long losers / short winners, 7 pairs): gross edge exists in one corner (reversal of z>=2.5 moves in the 15-minute return, 1 h hold, gross about +17 bps) but net is at most +6.4 bps, t 1.18, and the sign flips by year (the z>=2.5 cell: +20, +0.1, -2.9, -3.4 bps for 2021-2024).
7. F6 time structure: the best 5-minute-of-day, hour-of-week, funding-window and US-open (09:30 ET) cells chosen on the first half of DEV all lose money on the second half (net -7 to -19 bps), as expected from selecting among 288 + 168 + 72 + 4 candidates. Funding-rate-bucket cells with high first-half t were 0 of 72 with second-half t >= 2.
8. Why it fails in one line: a 5m taker round trip costs about 10-12 bps (4 + 4 fee plus 2-6 slippage; stop exits +5 bps), while the mean gross move after the 5m-bar signals we tested is below that (gross column in the tables). Only rare extreme events (flush plus OI collapse, 6-sigma bars) show gross edges above cost, and those are too rare (0.2-0.7 a day over 7 pairs) to reach t = 3 in 2.5-3.5 years.
9. Fee sensitivity: at the 5 bps fee every number is worse by about 2 bps per trade (column 'mean @5bp fee'). The 4 bps promotional fee is a precondition for even the closest leads.
10. Leak checks: all 8 signal families plus flush+OI and the cross-section ranking: 0 mismatches in 200 random timestamps each (half of the samples at bars where the signal fires); a deliberately leaky control (looks at the next close) is caught in 200 of 200. Simulator checked against an independent plain-Python implementation on 3 configurations: trade lists identical (14143, 5760, 8397 trades).
11. What is NOT verified: TEST (by design); the one-minute-delay run; funding payments are not charged (holds are mostly < 1 h; F6 funding cells are the only ones touching it); fills are assumed at the bar open and stops at the stop price (+5 bps), no queue or partial-fill model; the 'rate' bucket for funding cells uses the settled rate, which is not fully known before the timestamp (pre-window cells have mild look-ahead, and still lose).
12. Multiple-testing note: 1560 DEV configurations plus about 340 F6 cells were looked at. With t >= 3 as the bar, a couple of false positives could be expected by chance; seeing no positive mean at all in F2, F3, F4, F5, F7 and F9, and a maximum t of 1.8 elsewhere, points to no edge net of cost rather than to a lack of search (the configurations are correlated, so the effective number of independent tests is lower).
13. Recommendation: do not move the live bot to 5-minute market-order tactics on this evidence. If the owner wants to keep investigating, the only lead worth a pre-registered forward test is item 5 (needs live open-interest 5m polling via the REST endpoint openInterestHist and about 6 months of paper trading to collect 30+ events), or the maker study in parallel.

## Method

- Data: Binance USDT-perpetual 5m klines for BTC, ETH, BNB, XRP, SOL, DOGE, ADA (cache of data.binance.vision zips; all seven series complete 2020-12 to 2026-12-10, XRP and SOL each have two short gaps, the longest 72 h). DEV = 2021-01-01 to 2024-06-30; 2020-12 is warm-up. Only data before 2024-07-01 was loaded in every DEV script (`eng.feats(sym, end=DEV1)`), so TEST bars were not in memory.
- Daily trend = sign(close - EMA200 of previous completed daily closes; daily history from 2019-09 where listed). 'with' = trade direction equals the trend side, 'against' = opposite.
- Signals use the closed bar i only; entry at open of bar i+1; exits: stop (intrabar, stop wins ties, fill at stop price or open if opened through it, + 5 bps slippage), target (k x risk, filled at the target price), time or mean-cross exits decided at a bar close and filled at the next open. One position per pair at a time; no cap across pairs.
- Costs per side: fee 4.0 bps + slippage 1 bp (BTC, ETH) or 2 bps (others); stop exits 5 bps slippage. Stress x1.5 and fee 5.0 are implemented (`eng.net(mult=..., fee=...)`); the 5 bp column is in every table. Funding payments are not charged.
- Statistics: trades, trades/day (all seven pairs), mean/median net bps per trade (per unit of notional), win %, PF, t of the mean of daily sums (all calendar days of the period, zero days included), mean per pair and per year, mean hold, worst day, max drawdown of the cumulative daily sum. R = net / stop distance exists in the result files (`R`), but its mean is dominated by trades with very tight stops (flush bar closing at its low), so it is not used for decisions.
- Code: `load.py`, `eng.py` (data, features, numba simulator, costs, statistics), `fam.py` (signal functions), `run_dev1.py` (F1,F2,F3,F4,F5,F7,F9), `run_dev2.py` (F6), `run_dev3.py` and `run_dev5.py` (F8, F1-OI extension), `run_dev4.py` (F1-OI), `leak.py`, `leak2.py`, `verify_sim.py`, `mkreport.py`. Result tables: `res_*.pkl`.

## Configurations tried

| family | configurations (each view counted) |
|---|---|
| F1 flush reversal (32 signal sets x 5 exits x 3 views) | 480 |
| F1-OI flush + OI drop, first grid | 324 |
| F1-OI extension | 144 |
| F2 failed breakout | 72 |
| F3 impulse continuation | 144 |
| F4 BTC lead-lag | 18 |
| F5 order flow | 144 |
| F7 channel breakout, ATR trail, vol regime | 54 |
| F8 cross-section, first grid | 96 |
| F8 refinement around the best corner | 54 |
| F9a prior-day-level sweep (own idea) | 18 |
| F9b compression breakout (own idea) | 12 |
| **total, F1-F5, F7-F9** | **1560** |

F6 time structure is a selection procedure, not a grid: 288 slots x 3 holds (top 10 by first-half |t|), 168 hours-of-week (top 10), 72 funding cells (3 settlement times x 4 windows x 6 rate buckets, direction fixed on the first half), 4 US-open cells = 80 evaluated rules on the second half out of about 1,200 candidate cells. Disclosure of adaptive steps on DEV: the F1 grid was widened once after a first look (added k = 6 sigma and a 24-bar exit; the narrower first run had best mean -1.1 bps); F1-OI was extended once (higher OI thresholds, 6-bar window) after the first OI run; F8 got one refinement grid. All of that happened on DEV only.

## Pre-declared grids and DEV tables

Columns: `gross` = mean before costs, `mean net` = after 4 bps fee + slippage, `daily t` from daily sums, `pairs>0` of 7, `all yrs>0` = 1 if every calendar year of DEV is positive. Tables show the 6 best configurations by mean net; the line above each table summarises all.

### Family 1: flush reversal / squeeze

Grid: k in {2.5,3.5,4.5,6} sigma (return / std of previous 288 returns); volume ratio m in {1,2.5} x 288-bar mean; taker-sell share >= {0, 0.6} (mirror for squeezes: taker-buy share); ATR14 >= {0,30} bps; stop at the flush bar extreme; exits: 3, 6, 12, 24 bars or close crosses EMA(36) (max 48 bars); views all / with trend / against trend.

480 configs; mean>0: 18; t>=3: 0; best mean 10.9 bps; best t 1.05; median of means -11.4 bps

| view | k | m | taker sh | ATR>= | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| with | 6.0 | 2.5 | 0.6 | 30 | ema | 48 | 859 | 0.7 | 24.6 | 10.9 | -31.1 | 26.2 | 1.21 | 1.05 | 4 | 0 | 7.4 | 8.9 |
| with | 6.0 | 1.0 | 0.6 | 30 | ema | 48 | 861 | 0.7 | 24.0 | 10.2 | -31.2 | 26.1 | 1.19 | 0.99 | 4 | 0 | 7.4 | 8.2 |
| with | 6.0 | 2.5 | 0.6 | 30 | time | 3 | 859 | 0.7 | 21.3 | 7.9 | -24.0 | 32.9 | 1.20 | 0.96 | 4 | 0 | 1.3 | 5.9 |
| with | 6.0 | 1.0 | 0.6 | 30 | time | 3 | 861 | 0.7 | 20.7 | 7.3 | -24.1 | 32.9 | 1.18 | 0.88 | 4 | 0 | 1.3 | 5.3 |
| with | 6.0 | 2.5 | 0.6 | 30 | time | 24 | 859 | 0.7 | 21.0 | 7.2 | -32.2 | 23.6 | 1.14 | 0.68 | 4 | 0 | 7.5 | 5.2 |
| with | 6.0 | 1.0 | 0.6 | 30 | time | 24 | 861 | 0.7 | 20.3 | 6.6 | -32.3 | 23.6 | 1.12 | 0.62 | 4 | 0 | 7.5 | 4.6 |
| with | 6.0 | 2.5 | 0.6 | 30 | time | 6 | 859 | 0.7 | 20.1 | 6.5 | -27.8 | 29.2 | 1.14 | 0.71 | 4 | 0 | 2.3 | 4.5 |
| with | 6.0 | 1.0 | 0.6 | 30 | time | 6 | 861 | 0.7 | 19.5 | 5.9 | -28.0 | 29.2 | 1.13 | 0.64 | 4 | 0 | 2.3 | 3.9 |


Average net mean by view over all F1 configs: against: -13.8, all: -10.0, with: -6.3 bps. Year means of the best F1 cell (with trend): {2021: 30.7, 2022: -6.1, 2023: -6.0, 2024: 9.3}; per pair (BTC, ETH, BNB, XRP, SOL, DOGE, ADA): [np.float64(-5.0), np.float64(-2.0), np.float64(37.5), np.float64(-14.8), np.float64(30.4), np.float64(26.4), np.float64(24.9)].

### Family 1 + open interest (DEV 2022-01-01 to 2024-06-30; OI = 5-minute `sum_open_interest` from data.binance.vision daily metrics, value stamped at the bar close)

Grid: k in {3.5,4.5,6}; OI change over w in {1,3} bars divided by its rolling 2016-bar std <= -zo, zo in {0 (no filter),1.5,3}; volume ratio >= 1; ATR >= {0,30}; exits 3 / 12 bars / EMA(36); three views. OI metrics are available from 2021-12 and were downloaded for 2022-01 to 2024-06 only (the TEST period was not downloaded).

324 configs; mean>0: 13; t>=3: 0; best mean 8.7 bps; best t 0.76; median of means -9.8 bps

| view | k | OI z | w | ATR>= | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| against | 6.0 | 3.0 | 3 | 30 | ema | 48 | 553 | 0.6 | 22.3 | 8.7 | -36.8 | 32.9 | 1.15 | 0.57 | 5 | 0 | 12.3 | 6.7 |
| against | 4.5 | 3.0 | 3 | 30 | ema | 48 | 851 | 0.9 | 21.3 | 7.7 | -32.6 | 33.3 | 1.15 | 0.76 | 5 | 0 | 10.6 | 5.7 |
| against | 6.0 | 3.0 | 3 | 30 | time | 3 | 556 | 0.6 | 18.9 | 5.9 | -17.9 | 41.7 | 1.15 | 0.57 | 4 | 0 | 1.8 | 3.9 |
| against | 6.0 | 3.0 | 3 | 0 | ema | 48 | 706 | 0.8 | 19.1 | 5.8 | -31.1 | 34.0 | 1.11 | 0.48 | 5 | 0 | 11.9 | 3.8 |
| against | 3.5 | 3.0 | 3 | 30 | ema | 48 | 1213 | 1.3 | 18.9 | 5.3 | -28.9 | 30.9 | 1.12 | 0.68 | 5 | 0 | 8.9 | 3.3 |
| against | 4.5 | 3.0 | 3 | 0 | ema | 48 | 1115 | 1.2 | 18.3 | 4.9 | -28.0 | 34.1 | 1.11 | 0.63 | 5 | 0 | 10.3 | 2.9 |
| against | 6.0 | 1.5 | 3 | 30 | ema | 48 | 768 | 0.8 | 16.8 | 3.2 | -31.4 | 31.5 | 1.06 | 0.28 | 4 | 0 | 10.9 | 1.2 |
| against | 6.0 | 3.0 | 3 | 0 | time | 3 | 709 | 0.8 | 16.0 | 3.2 | -16.5 | 40.8 | 1.09 | 0.39 | 4 | 0 | 1.8 | 1.2 |


Average net mean by OI threshold and view (bps): 

|   s_zo |   against |   all |   with |
|-------:|----------:|------:|-------:|
|    0   |     -10.1 | -10.2 |  -11   |
|    1.5 |      -5.9 |  -9   |  -13.6 |
|    3   |      -2.1 |  -7.1 |  -14.6 |

### Family 1 + OI, extension (after seeing the first OI run)

Grid: k in {4.5,6}; OI z <= -zo, zo in {3,4.5,6}; w in {3,6} bars; ATR {0,30}; exits 3 / 12 / EMA; views all and against.

144 configs; mean>0: 93; t>=3: 0; best mean 72.2 bps; best t 1.77; median of means 3.7 bps

| view | k | OI z | w | ATR>= | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| against | 6.0 | 6.0 | 6 | 30 | ema | 48 | 156 | 0.2 | 85.2 | 72.2 | -27.7 | 42.9 | 2.28 | 1.74 | 6 | 1 | 16.5 | 70.2 |
| against | 6.0 | 6.0 | 6 | 0 | ema | 48 | 170 | 0.2 | 77.9 | 64.9 | -30.8 | 42.4 | 2.19 | 1.72 | 6 | 1 | 16.1 | 62.9 |
| against | 4.5 | 6.0 | 6 | 30 | ema | 48 | 206 | 0.2 | 65.5 | 52.3 | -26.6 | 41.7 | 1.99 | 1.67 | 6 | 1 | 15.0 | 50.3 |
| against | 4.5 | 6.0 | 6 | 0 | ema | 48 | 224 | 0.2 | 60.0 | 46.9 | -27.1 | 41.1 | 1.91 | 1.64 | 6 | 1 | 14.6 | 44.9 |
| all | 6.0 | 6.0 | 6 | 30 | ema | 48 | 298 | 0.3 | 54.9 | 42.0 | -27.2 | 43.6 | 1.73 | 1.77 | 6 | 1 | 17.1 | 40.0 |
| against | 6.0 | 6.0 | 6 | 30 | time | 12 | 155 | 0.2 | 54.0 | 40.9 | -31.3 | 41.3 | 1.77 | 1.25 | 6 | 1 | 6.6 | 38.9 |
| against | 6.0 | 4.5 | 6 | 30 | ema | 48 | 239 | 0.3 | 51.1 | 37.8 | -33.1 | 38.1 | 1.62 | 1.34 | 5 | 0 | 15.4 | 35.8 |
| all | 6.0 | 6.0 | 6 | 0 | ema | 48 | 322 | 0.4 | 50.3 | 37.3 | -31.2 | 42.5 | 1.67 | 1.72 | 6 | 1 | 16.6 | 35.3 |


Year means of the best F1-OI2 cell: {2022: 13.9, 2023: 101.9, 2024: 93.4}; per pair: [np.float64(-22.5), np.float64(28.0), np.float64(34.7), np.float64(149.0), np.float64(76.9), np.float64(138.4), np.float64(63.0)]. Daily t is only about 1.7 because there are 156 trades in 912 days; the sampling error of the mean is about +-40 bps.

### Family 2: failed breakout (liquidity sweep)

Grid: prior N-bar low/high, N in {24,72,288}; bar trades through and closes back inside; minimum risk (close to bar extreme) {0,25} bps; stop at the bar extreme; exits: target 1R or 2R (max 36 bars), time 6 or 12 bars; views.

72 configs; mean>0: 0; t>=3: 0; best mean -9.2 bps; best t -5.98; median of means -12.6 bps

| view | N | min risk | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| with | 288 | 25 | time | 6 | 11283 | 8.8 | 3.8 | -9.2 | -39.3 | 38.6 | 0.77 | -6.61 | 0 | 0 | 3.8 | -11.2 |
| with | 288 | 25 | time | 12 | 11283 | 8.8 | 3.6 | -9.7 | -44.4 | 35.0 | 0.79 | -5.98 | 0 | 0 | 6.6 | -11.7 |
| with | 288 | 0 | time | 6 | 16566 | 13.0 | 2.7 | -10.6 | -27.2 | 33.3 | 0.69 | -10.26 | 0 | 0 | 3.3 | -12.6 |
| with | 288 | 0 | time | 12 | 16566 | 13.0 | 2.6 | -10.9 | -31.6 | 29.8 | 0.72 | -9.09 | 0 | 0 | 5.6 | -12.9 |
| all | 288 | 25 | time | 6 | 25706 | 20.1 | 2.0 | -11.0 | -40.2 | 37.6 | 0.72 | -12.25 | 0 | 0 | 3.7 | -13.0 |


### Family 3: impulse continuation

Grid: return z >= k in {2,3,4}; volume ratio >= {1.5,3}; close in top/bottom 20 % of the bar; ATR >= {0,30}; stop 2 ATR; exits: 3 or 12 bars, ATR trail 2 or 3 (max 288 bars).

144 configs; mean>0: 0; t>=3: 0; best mean -8.7 bps; best t -1.75; median of means -18.3 bps

| view | k | vol x | ATR>= | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| with | 3 | 1.5 | 30 | time | 12 | 8215 | 6.4 | 4.0 | -8.7 | -33.9 | 40.2 | 0.87 | -2.64 | 1 | 0 | 9.2 | -10.7 |
| with | 3 | 1.5 | 0 | time | 12 | 11050 | 8.7 | 3.8 | -8.9 | -30.8 | 38.0 | 0.84 | -3.56 | 1 | 0 | 9.0 | -10.9 |
| with | 4 | 1.5 | 30 | time | 12 | 3751 | 2.9 | 3.8 | -9.0 | -37.6 | 40.0 | 0.88 | -1.75 | 1 | 0 | 8.9 | -11.0 |
| with | 4 | 1.5 | 0 | time | 12 | 4893 | 3.8 | 3.7 | -9.1 | -36.7 | 37.7 | 0.86 | -2.22 | 1 | 0 | 8.6 | -11.1 |
| with | 3 | 3.0 | 0 | time | 3 | 8182 | 6.4 | 2.6 | -9.3 | -16.8 | 38.6 | 0.78 | -4.26 | 0 | 0 | 2.7 | -11.3 |


### Family 4: BTC lead-lag

Grid: BTC 5m return z >= k in {2,3,4}; alt residual (against rolling 2016-bar beta) z <= -z0, z0 in {0,1}; enter the alt in BTC direction; exit after 1, 2, 3 bars; 3 ATR disaster stop; 6 alts, view all only.

18 configs; mean>0: 0; t>=3: 0; best mean -6.7 bps; best t -3.01; median of means -11.0 bps

| view | BTC z | resid z | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| all | 4 | 1 | time | 3 | 6706 | 5.3 | 5.1 | -6.7 | -12.0 | 39.5 | 0.80 | -3.01 | 0 | 0 | 2.9 | -8.7 |
| all | 3 | 1 | time | 3 | 12303 | 9.6 | 3.8 | -8.0 | -12.5 | 38.0 | 0.75 | -4.97 | 0 | 0 | 2.9 | -10.0 |
| all | 4 | 1 | time | 2 | 6897 | 5.4 | 3.1 | -8.6 | -13.2 | 37.0 | 0.72 | -4.24 | 0 | 0 | 2.0 | -10.6 |
| all | 4 | 0 | time | 3 | 8915 | 7.0 | 2.5 | -9.3 | -14.1 | 38.0 | 0.73 | -4.12 | 0 | 0 | 2.9 | -11.3 |
| all | 4 | 0 | time | 2 | 9191 | 7.2 | 2.0 | -9.8 | -14.4 | 35.6 | 0.69 | -4.65 | 0 | 0 | 2.0 | -11.8 |


### Family 5: order-flow imbalance (taker buy volume)

Grid: imbalance = (2 taker-buy - volume) / volume summed over n in {1,3,6} bars, z-scored over 2016 bars, |z| >= {1.5,2.5}; momentum or reversal; absorption variant (heavy taker selling while the n-bar return >= 0 -> long, n in {3,6}); exits 3, 6, 12 bars; 3 ATR stop.

144 configs; mean>0: 0; t>=3: 0; best mean -8.4 bps; best t -2.65; median of means -11.6 bps

| view | mode | n | z | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| against | abs | 3 | 2.5 | time | 6 | 782 | 0.6 | 3.8 | -8.4 | -10.6 | 37.6 | 0.68 | -3.29 | 1 | 0 | 5.7 | -10.4 |
| against | abs | 3 | 2.5 | time | 12 | 772 | 0.6 | 3.6 | -8.9 | -12.1 | 40.5 | 0.74 | -2.65 | 2 | 0 | 10.8 | -10.9 |
| all | abs | 3 | 2.5 | time | 12 | 1463 | 1.1 | 3.2 | -9.3 | -13.7 | 38.9 | 0.73 | -3.65 | 0 | 0 | 10.8 | -11.3 |
| all | abs | 3 | 2.5 | time | 6 | 1499 | 1.2 | 2.7 | -9.5 | -10.7 | 37.7 | 0.63 | -5.32 | 0 | 0 | 5.7 | -11.5 |
| with | rev | 6 | 2.5 | time | 6 | 10371 | 8.1 | 2.3 | -9.7 | -8.6 | 39.6 | 0.64 | -11.29 | 0 | 0 | 5.5 | -11.7 |


### Family 7: channel breakout with ATR trailing exit, only when the 5m range is large

Grid: close above/below prior N-bar high/low, N in {48,96,288}; ATR14 >= {20,30,45} bps; initial stop and trail k in {2,3} x ATR, max 288 bars; views. The regime filter (ATR >= 30 bps) was also a parameter in F1 and F3 (columns ATR>=).

54 configs; mean>0: 0; t>=3: 0; best mean -12.6 bps; best t -2.55; median of means -19.5 bps

| view | N | ATR>= | trail k | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| with | 288 | 30 | 3 | trail | 3 | 6137 | 4.8 | 2.2 | -12.6 | -63.9 | 32.1 | 0.84 | -3.03 | 0 | 0 | 22.8 | -14.6 |
| with | 288 | 20 | 3 | trail | 3 | 7384 | 5.8 | 1.9 | -12.8 | -58.3 | 30.8 | 0.82 | -3.58 | 0 | 0 | 22.1 | -14.8 |
| with | 288 | 45 | 3 | trail | 3 | 4114 | 3.2 | 0.1 | -14.7 | -76.2 | 33.0 | 0.84 | -2.55 | 0 | 0 | 23.0 | -16.7 |
| with | 288 | 20 | 2 | trail | 2 | 8776 | 6.9 | -0.1 | -14.9 | -50.8 | 29.3 | 0.75 | -5.90 | 0 | 0 | 11.0 | -16.9 |
| with | 48 | 20 | 3 | trail | 3 | 19404 | 15.2 | -0.2 | -15.0 | -55.4 | 28.8 | 0.77 | -7.31 | 0 | 0 | 22.3 | -17.0 |


### Own idea A: sweep of the previous UTC day high/low

Grid: Why an edge was expected: stops and breakout orders cluster at the previous day extremes; a sweep that closes back inside should leave price with no buyers/sellers left. Long when the low breaks the prior day low and the bar closes above it (mirror short); min risk {0,25} bps; stop at the bar extreme; exits 12 bars, target 1R / 2R (max 72 bars).

18 configs; mean>0: 0; t>=3: 0; best mean -11.4 bps; best t -6.65; median of means -13.6 bps

| view | min risk | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| with | 25 | tgt | 2 | 8867 | 6.9 | 2.1 | -11.4 | -47.4 | 35.1 | 0.78 | -6.65 | 0 | 0 | 12.1 | -13.4 |
| with | 25 | tgt | 1 | 9917 | 7.8 | 1.6 | -11.5 | 10.9 | 50.1 | 0.71 | -9.96 | 0 | 0 | 5.6 | -13.5 |
| with | 0 | tgt | 2 | 13731 | 10.8 | 1.5 | -12.1 | -32.4 | 33.7 | 0.70 | -10.38 | 0 | 0 | 8.8 | -14.1 |
| with | 0 | tgt | 1 | 16385 | 12.8 | 0.6 | -12.6 | -19.7 | 43.1 | 0.59 | -16.11 | 0 | 0 | 3.8 | -14.6 |


### Own idea B: compression then expansion

Grid: Why: volatility clusters; the narrowest 5m range of the last M in {12,36} bars followed by a bar that breaks it on volume >= 1.5 x suggests the start of a move. Enter in the break direction, stop 1.5 ATR, exits 12 bars or 2 ATR trail.

12 configs; mean>0: 0; t>=3: 0; best mean -13.6 bps; best t -6.49; median of means -16.3 bps

| view | M | exit | exit par | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars | mean @5bp fee |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| with | 12 | time | 12 | 8299 | 6.5 | -0.8 | -13.6 | -30.2 | 34.4 | 0.69 | -7.99 | 0 | 0 | 8.6 | -15.6 |
| all | 36 | time | 12 | 4608 | 3.6 | -1.5 | -14.6 | -31.9 | 31.7 | 0.63 | -8.92 | 0 | 0 | 8.0 | -16.6 |
| against | 36 | time | 12 | 2320 | 1.8 | -1.5 | -14.7 | -32.2 | 31.6 | 0.64 | -6.49 | 0 | 0 | 8.0 | -16.7 |
| all | 12 | time | 12 | 15908 | 12.5 | -2.3 | -15.2 | -30.8 | 34.1 | 0.66 | -12.50 | 0 | 0 | 8.6 | -17.2 |


### Family 8: cross-section (7 pairs)

Grid: look-back L in {1,3,12,36} bars (5m, 15m, 1h, 3h), hold = rebalance period in {1,3,12} bars, reversal or momentum, 1 or 2 legs each side, only legs with |z| >= {0, 2.5} (z = L-bar return / (sigma sqrt(L))). Every leg pays full round-trip costs. Refinement (after seeing it): L in {2,3,6}, hold {6,12,24}, z >= {2,2.5,3.5}, reversal.

96 configs; mean>0: 4; t>=3: 0; best mean 5.8 bps; best t 1.18; median of means -11.6 bps

| L | hold | mode | legs | z>= | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 3 | 12 | rev | 1 | 2.5 | 2504 | 2.0 | 17.7 | 5.8 | 4.4 | 51.8 | 1.10 | 1.18 | 4 | 0 | 12.0 |
| 3 | 12 | rev | 2 | 2.5 | 3747 | 2.9 | 14.8 | 2.9 | 2.2 | 50.8 | 1.05 | 0.77 | 4 | 0 | 12.0 |
| 1 | 12 | rev | 1 | 2.5 | 3338 | 2.6 | 13.6 | 1.2 | -0.1 | 49.9 | 1.02 | 0.40 | 3 | 0 | 12.0 |
| 1 | 12 | rev | 2 | 2.5 | 5085 | 4.0 | 12.4 | 0.2 | -1.6 | 49.2 | 1.00 | 0.09 | 3 | 0 | 12.0 |
| 12 | 12 | rev | 2 | 2.5 | 3939 | 3.1 | 9.6 | -2.3 | 0.0 | 50.0 | 0.96 | -0.79 | 2 | 0 | 12.0 |
| 12 | 12 | rev | 1 | 2.5 | 2569 | 2.0 | 9.6 | -2.4 | 2.6 | 51.1 | 0.96 | -0.65 | 2 | 0 | 12.0 |

Refinement: 54 configs; mean>0: 13; t>=3: 0; best mean 6.4 bps; best t 1.18; median of means -3.6 bps

| L | hold | legs | z>= | trades | /day | gross bps | mean net | median | win % | PF | daily t | pairs>0 (of 7) | all yrs>0 | hold bars |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 3 | 12 | 1 | 3.5 | 1003 | 0.8 | 17.9 | 6.4 | 5.3 | 51.8 | 1.10 | 0.85 | 4 | 0 | 12.0 |
| 6 | 24 | 2 | 3.5 | 713 | 0.6 | 17.5 | 6.1 | 6.6 | 51.9 | 1.08 | 0.71 | 5 | 0 | 24.0 |
| 3 | 12 | 2 | 3.5 | 1458 | 1.1 | 17.4 | 5.9 | 1.3 | 50.5 | 1.09 | 0.91 | 4 | 0 | 12.0 |
| 3 | 12 | 1 | 2.5 | 2504 | 2.0 | 17.3 | 5.8 | 4.4 | 51.8 | 1.10 | 1.18 | 4 | 0 | 12.0 |
| 6 | 12 | 2 | 3.5 | 1445 | 1.1 | 16.3 | 4.8 | 1.0 | 50.4 | 1.08 | 0.78 | 3 | 0 | 12.0 |

Year means of the best refinement cell: {2021: 21.8, 2022: -3.3, 2023: -3.1, 2024: 8.3} (the sign changes between years).

### Family 6: time structure (first half of DEV 2021-01 to 2022-09 for selection, second half 2022-10 to 2024-06 for the check)

Clock rules (net means, bps; H1 = selection half, H2 = check half; H2 trades/mean/t are out of sample):

| rule | candidates | H1 mean net | H1 t | H2 trades | H2 mean net | H2 daily t |
|---|---|---|---|---|---|---|
| slot-of-day (288 slots) top10 by |t| on H1, hold 5min | 288 | -8.1 | -18.7 | 44730 | -11.1 | -50.6 |
| slot-of-day (288 slots) top10 by |t| on H1, hold 15min | 288 | -6.3 | -7.9 | 44723 | -11.5 | -27.7 |
| slot-of-day (288 slots) top10 by |t| on H1, hold 60min | 288 | -0.6 | -0.3 | 44730 | -12.9 | -9.9 |
| hour-of-week (168) top10 by |t| on H1, hold 60min | 168 | 10.4 | 3.4 | 6398 | -13.6 | -8.0 |
| US open 09:30 ET, start -30min, hold 30min, dir=1 | 4 | -7.4 | -2.6 | 4473 | -14.8 | -7.4 |
| US open 09:30 ET, start +0min, hold 30min, dir=-1 | 4 | -10.4 | -2.3 | 4473 | -7.1 | -3.2 |
| US open 09:30 ET, start -30min, hold 60min, dir=1 | 4 | -8.5 | -1.7 | 4473 | -19.2 | -7.4 |
| US open 09:30 ET, start +0min, hold 60min, dir=-1 | 4 | -6.0 | -1.1 | 4473 | -9.8 | -3.2 |


Funding windows (72 cells with enough events; direction fixed on H1; window 30 or 60 min before or after 00/08/16 UTC; rate buckets neg / low / base / high / extreme): 5 cells have positive H2 net, 0 have H2 t >= 2. Top 6 by H1 gross t:

| cell                                  |   dir |   H1_n |   H1_gross_dir |   H1_t_gross |   H2_n |   H2_gross_dir |   H2_net |   H2_t |
|:--------------------------------------|------:|-------:|---------------:|-------------:|-------:|---------------:|---------:|-------:|
| funding 16:00 post 30min rate=extreme |     1 |    898 |           31.4 |          4.3 |    244 |           -2.9 |    -14.4 |   -1.1 |
| funding 16:00 post 60min rate=extreme |     1 |    898 |           23.5 |          2.8 |    244 |           11.3 |     -0.2 |   -0   |
| funding 08:00 post 60min rate=extreme |     1 |    848 |           19.6 |          2.3 |    247 |           15.9 |      4.4 |    0.4 |
| funding 08:00 pre 60min rate=neg      |     1 |   1162 |           12.7 |          2.1 |   1000 |            2.8 |     -9   |   -2.5 |
| funding 16:00 pre 30min rate=any      |     1 |   4456 |            5.8 |          1.9 |   4473 |           -2.2 |    -13.6 |   -5.6 |
| funding 16:00 post 60min rate=low     |    -1 |    579 |           12.1 |          1.9 |   1055 |            3.7 |     -7.4 |   -2.5 |

The 13:30-14:30 UTC window is covered by the DST-aware 09:30 ET rules above (13:30 UTC in summer, 14:30 UTC in winter).

## Finalists

None. Criteria on DEV: mean net > 0 at base costs, daily t >= 3, >= 5 of 7 pairs positive, every DEV year positive, all parameter neighbours positive. Not one configuration reaches t >= 3 (max 1.77). `finalists.json` therefore lists zero configurations, and TEST (2024-07-01 to 2026-11-30), TEST at 1.5 x costs and the one-minute-delay run were not executed. Closest candidates on DEV, with the criteria they fail:

| candidate (DEV) | trades (/day) | mean net bps | daily t | pairs>0 | years | fails |
|---|---|---|---|---|---|---|
| F1 flush >= 6 sigma, with trend, taker-sell >= 60 %, ATR >= 30, exit EMA(36) | 859 (0.67) | 10.9 | 1.05 | 4 | not all positive | t, pairs, years |
| F1-OI2 flush >= 6 sigma against trend, OI z <= -6 (6 bars), ATR >= 30, exit EMA(36) | 156 (0.17) | 72.2 | 1.74 | 6 | 2022-24 all positive | t only; the neighbour check was not completed because t fails first (93 of 144 OI2 configs have mean > 0) |
| F8b reversal of 15m z >= 3.5 moves, 1 leg, 1 h hold | 1003 | 6.4 | 0.85 | 4 | 2021 only | t, pairs, years |


## Leak checks

For each signal family the signal and stop at a random bar were computed from data truncated at that bar and compared with the signal computed from the full series (slice 2022-03 to 2022-10, 4 symbols, 200 random timestamps per family, every second sample drawn from bars where the full-series signal fires; the last 30 bars of the signal vector are compared as well):

| family | mismatches / 200 |
|---|---|
| flush | 0 |
| fail | 0 |
| impulse | 0 |
| leadlag | 0 |
| chan | 0 |
| pdsweep | 0 |
| compress | 0 |
| flow-abs | 0 |
| flow-mom | 0 |
| POSITIVE-CONTROL (leaky) | 200 |
| flush + open interest | 0 |
| cross-section rank (L in 1,3,12,36) | 0 |

F6 rules depend only on the clock, the funding rate bucket and (for selection) the first half of DEV; they have no bar-close signal to leak. The simulator was checked against an independent per-bar Python implementation for a failed-breakout (target exit), an impulse (ATR trail) and a flush (EMA exit) configuration on ETH: identical trade lists and gross returns (`verify_sim.py`).

## Rule specification and live requirements

No configuration passes, so there is nothing to implement. If the owner wants the lead in summary item 5 followed up, the rule to forward-test (frozen now, not validated) would be: on a closed 5m bar, long if return / sigma288 <= -6 and the open-interest change over the last 6 five-minute snapshots / its 2016-snapshot std <= -6 while the daily close is below EMA200 of prior completed days (short mirror: >= +6 and OI z <= -6 while above EMA200), ATR14 >= 30 bps, volume >= 1x its 288-bar mean; market order at the next open; stop at the signal bar's low (high); exit at the first bar close back across EMA(36) or after 48 bars, whichever first (market order at the next open). Needs the bot to poll openInterestHist (5m) each minute, place the stop within seconds, and expects about one trade per 6 days across the seven pairs.


# Follow-up: one TEST look at the frozen open-interest flush rule (ordered by the coordinator)

The rule was written to `finalists.json` (every parameter) before any TEST price or open-interest data was downloaded or read, and run once (`test_once.py`, which refuses to run twice; raw output `test_result.json`). It is NOT a DEV-qualified finalist (DEV t 1.74, grid widened to find it); this is a single exploratory look. Frozen rule, both sides: closed 5m bar with return z <= -6 (long) or >= +6 (short) against the 288-bar sigma, volume >= 1x its 288-bar mean, ATR14 >= 30 bps, 6-bar open-interest change z <= -6 (2016-bar std), trade AGAINST the daily EMA200 trend (long only below it, short only above it); market entry at the next open; stop at the signal bar's extreme (+5 bps slippage); exit at the first close back across EMA(36) (market at the next open) or after 48 bars; one position per pair.

## DEV (2022-01 to 2024-06) versus TEST (2024-07 to 2026-11)

| run | trades | /day | mean net bps | median | win % | PF | daily t | pairs>0 | worst trade bps | mean hold min | gross bps |
|---|---|---|---|---|---|---|---|---|---|---|---|
| DEV, base costs | 156 | 0.17 | 72.2 | -27.7 | 43 | 2.28 | 1.74 | 6 | -383 | 82 | 85.2 |
| **TEST, base costs** | 84 | 0.10 | -45.6 | -40.8 | 31 | 0.47 | -1.17 | 1 | -962 | 68 | -32.2 |
| DEV, costs x1.5 | 156 | 0.17 | 65.6 | -34.0 | 43 | 2.09 | 1.59 | 6 | -391 | 82 | 85.2 |
| TEST, costs x1.5 | 84 | 0.10 | -52.3 | -47.3 | 31 | 0.43 | -1.32 | 1 | -969 | 68 | -32.2 |
| DEV, 5 bps fee | 156 | 0.17 | 70.2 | -29.7 | 43 | 2.22 | 1.70 | 6 | -385 | 82 | 85.2 |
| TEST, 5 bps fee | 84 | 0.10 | -47.6 | -42.8 | 31 | 0.46 | -1.22 | 1 | -964 | 68 | -32.2 |
| DEV, entry delayed 1 min | 139 | 0.15 | 38.5 | -30.7 | 42 | 1.59 | 1.29 | 6 | -370 | 92 | 51.4 |
| TEST, entry delayed 1 min | 68 | 0.08 | -41.7 | -39.6 | 37 | 0.48 | -1.50 | 2 | -389 | 83 | -28.7 |
| TEST, delayed 1 min and costs x1.5 | 68 | 0.08 | -48.2 | -46.9 | 37 | 0.43 | -1.70 | 2 | -396 | 83 | -28.7 |

Delayed entry = open of the 1-minute bar that starts one minute after the 5m bar open (from the 1m klines); the stop is still checked on the whole 5m entry bar, so this is conservative; trades whose delayed price is already through the stop are skipped (hence fewer trades). TEST open-interest coverage was 100 % for all seven pairs (one missing daily file, XRP 2024-10-10, re-downloaded).

Per pair, net bps, base costs (BTC, ETH, BNB, XRP, SOL, DOGE, ADA):

| | BTC | ETH | BNB | XRP | SOL | DOGE | ADA |
|---|---|---|---|---|---|---|---|
| DEV | -23 | 28 | 35 | 149 | 77 | 138 | 63 |
| TEST | -62 | -41 | -68 | -23 | 10 | -96 | -50 |

Per calendar year, net bps, base costs: DEV {'2022': 14, '2023': 102, '2024': 93}; TEST {'2024': -45, '2025': -119, '2026': -10}.

TEST worst day -2878 bps, max drawdown of the cumulative daily sum 4376 bps; stops ended 62 % of TEST trades (DEV 49 %). DEV mean is tail-driven: its best single trade is +1954 bps (without it the DEV mean falls by about 12 bps) and its median is -28; the DEV edge also halves with a one-minute entry delay (72 -> 39 bps).

**TEST verdict: fails.** Mean -45.6 bps net (gross -32.2), t -1.17, 1 of 7 pairs positive, no positive year; worse with delay, 1.5x costs and the 5 bps fee. The DEV lead did not replicate. No second TEST run was made and nothing was tuned afterwards.

## Exploratory (DEV dates only): same frozen rule on other coins

Coin choice (cannot see performance): all USDT perpetuals in the data.binance.vision archive (930 symbol folders) that have a monthly 1d kline file for 2021-12 (138 symbols), minus the seven study pairs, ranked by the sum of `quote_volume` over all their 2021 monthly 1d klines (`vol2021/`, `coins30.json`); top 30 taken. Caveats: contracts delisted before 2021-12 are missing; a coin listed during 2021 only counts its listed months (1000SHIB 8 months, GALA 4, ICP 8, MANA 10, ALICE 10); LUNA was delisted in 2022; the index-like contracts did not rank. List in order: 1000SHIBUSDT, DOTUSDT, LTCUSDT, MATICUSDT, AXSUSDT, ETCUSDT, EOSUSDT, LINKUSDT, SANDUSDT, AVAXUSDT, LUNAUSDT, BCHUSDT, FTMUSDT, FILUSDT, MANAUSDT, TRXUSDT, UNIUSDT, XLMUSDT, GALAUSDT, CHZUSDT, SUSHIUSDT, ATOMUSDT, AAVEUSDT, VETUSDT, ALICEUSDT, THETAUSDT, LRCUSDT, XTZUSDT, ICPUSDT, SXPUSDT.

Window: 2022-01-01 to 2024-02-29 only. The coin open-interest daily files were downloaded until the proxy throttled to a crawl; days after 2024-02-29 are missing for these coins, so this is 26 of the 30 months of the main DEV window. The same signal and trend code, the frozen parameters, same costs except slippage per side 2 bps (column A) and 5 bps (column B); stop exit slippage stays 5 bps in both. Coins with fewer than 3 trades have a meaningless t.

| coin | trades | mean net bps, slip 2 | daily t | win % | mean net bps, slip 5 |
|---|---|---|---|---|---|
| 1000SHIBUSDT | 32 | 16 | 0.45 | 47 | 12 |
| DOTUSDT | 15 | 10 | 0.26 | 40 | 6 |
| LTCUSDT | 13 | 127 | 1.17 | 38 | 122 |
| MATICUSDT | 15 | 3 | 0.13 | 40 | -1 |
| AXSUSDT | 12 | -31 | -0.81 | 33 | -35 |
| ETCUSDT | 19 | 137 | 1.70 | 53 | 132 |
| EOSUSDT | 13 | 150 | 2.13 | 77 | 145 |
| LINKUSDT | 12 | 45 | 1.10 | 50 | 40 |
| SANDUSDT | 27 | 48 | 0.78 | 41 | 43 |
| AVAXUSDT | 15 | 77 | 2.01 | 60 | 72 |
| LUNAUSDT | 1 | -197 | -1.00 | 0 | -200 |
| BCHUSDT | 4 | 344 | 1.08 | 50 | 339 |
| FTMUSDT | 15 | 18 | 0.44 | 40 | 13 |
| FILUSDT | 25 | 68 | 1.14 | 48 | 64 |
| MANAUSDT | 11 | -36 | -0.74 | 27 | -40 |
| TRXUSDT | 3 | 69 | 0.83 | 67 | 64 |
| UNIUSDT | 6 | 2 | 0.06 | 33 | -2 |
| XLMUSDT | 13 | 62 | 1.62 | 54 | 57 |
| GALAUSDT | 20 | 51 | 1.40 | 60 | 46 |
| CHZUSDT | 21 | 171 | 1.91 | 62 | 166 |
| SUSHIUSDT | 8 | 76 | 1.07 | 62 | 71 |
| ATOMUSDT | 10 | -48 | -1.11 | 30 | -52 |
| AAVEUSDT | 6 | -22 | -0.61 | 17 | -25 |
| VETUSDT | 8 | -34 | -0.89 | 25 | -37 |
| ALICEUSDT | 12 | -47 | -0.67 | 42 | -51 |
| THETAUSDT | 16 | -26 | -0.84 | 31 | -31 |
| LRCUSDT | 8 | 185 | 1.31 | 50 | 181 |
| XTZUSDT | 7 | 117 | 1.07 | 57 | 112 |
| ICPUSDT | 6 | 66 | 0.67 | 50 | 62 |
| SXPUSDT | 10 | 131 | 0.90 | 40 | 127 |


Coins with at least one trade: 30 of 30 (no data or no OI: none). Pooled: slip 2 bps: 383 trades (0.48 a day), mean 54.0 bps, daily t 1.75, win 46 %, PF 1.93; slip 5 bps: mean 49.4 bps, daily t 1.61. Share of coins with positive mean (of those with trades): slip 2: 73 % (22/30); slip 5: 67 % (20/30); among coins with >= 8 trades: 74 % (17/23). Caution: these are the same calendar dates on which the rule was found, and flush events hit all coins on the same days, so the coins are not independent of the seven pairs; this says the DEV effect is not specific to the seven pairs, nothing about the future. The TEST look above is the real out-of-sample result and it was negative.

## Open-interest alignment and what the live bot needs

Findings (`align.py`, `lag_dev.py`):
- Metrics files: every row is stamped on an exact 5-minute boundary (minutes divisible by 5, seconds 0); BTC DEV series has 262,529 rows with 2 irregular gaps. Columns used: `sum_open_interest`.
- Which bar a stamp T describes: correlating |OI(T) - OI(T-5min)| with the volume of the 5m kline that OPENS at T + 5k minutes (mean over 7 pairs, 2022-2024), the correlation peaks at k = -1 (0.175), against 0.117 at k = 0 and 0.102 at k = -2. So the figure stamped T reflects the interval that ends at T, i.e. the close of the kline that opens at T-5min. The backtest used the figure stamped at the kline's close time (open_time + 5 min) at that bar's close: consistent with what an end-of-interval statistic is, but it is a figure that exists only AT the close.
- What I could NOT establish: how long after T the exchange makes the value available. The archive carries no publication time, and the live endpoints are geo-blocked from this environment (Binance answers 'Service unavailable from a restricted location'), so I could not measure latency. If the bot only sees the figure some seconds to minutes after T, the backtest assumed information the bot might not have at decision time. Sensitivity on DEV only (not TEST): using the figure stamped one bar earlier (i.e. only information up to the signal bar's open) gives 51 trades, mean +119 bps, t 1.76; two bars earlier 28 trades, mean +88, t 1.64 (the signal needs the OI collapse in the flush bar itself, so a late figure removes most events).
- Live data the bot would need: Binance `GET /futures/data/openInterestHist?symbol=...&period=5m` (history of 5m sumOpenInterest, only the last 30 days available, so it cannot be backfilled for the 6-bar and 2016-bar statistics beyond a month) or, more robust, poll `GET /fapi/v1/openInterest` (instantaneous) every minute for each pair and build its own 5-minute series (needs 2016 five-minute values, about 7 days, of warm-up). The pair's quote of the flush must be evaluated within seconds of the 5m close, because entry is at the next open; a figure that arrives a minute late means entering a minute late (the 1-minute delay run above: DEV mean 72 -> 38 bps, TEST -46 -> -42 bps).
- The archive's `sum_open_interest` and the live endpoints are presumably the same statistic, but this was not checked.

## Reading, three lines
1. The frozen rule fails out of sample: TEST mean -45.6 bps net (gross -32), t -1.17, 1 of 7 pairs positive, no year positive; worse with 1.5x costs, the 5 bps fee and a 1-minute delay. The DEV result (+72 bps, t 1.74) was a luck-plus-selection artefact, partly carried by one +1950 bps trade, and it halved with a one-minute delay already on DEV.
2. On other coins (DEV dates only) the same rule looks positive pooled, but those are the same market events on the same dates as the seven pairs, so it does not rescue the rule; the TEST result is the decision-relevant one.
3. Nothing in the taker families (including this lead) justifies moving the live bot to 5-minute market-order trading; alignment of the open-interest figure with the bar close is plausible but its live latency is unverified.
