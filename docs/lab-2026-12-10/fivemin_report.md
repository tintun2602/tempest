# Fast signal candles (5m, 15m) with the live rules: lab study (branch `lab-trades`, 2026-12-14)

## Summary (numbers from the scripts; no recommendation beyond the tables)

1. **No fast row has a positive edge after costs, at full or at half costs.** Net avg R per trade at 5+5 bps: F1 -0.027, F2 -0.067, F3 -0.140, F4 -0.025, F5 -0.020, F6 -0.044, F7 -0.109 (BASE 4h +0.137). At half costs (2.5+2.5): F1 -0.014, F2 -0.033, F3 -0.070, F4 -0.012, F5 -0.007, F6 -0.010, F7 -0.040. PF 0.60-0.83 at full costs. Before any cost the 5m/1d rows are flat (F1 -0.002, F4 +0.000 R a trade); only the tight-ATR rows show a gross edge (F6 +0.024, F7 +0.032), which the costs exceed (T2).
2. **Least bad:** F5 (15m signal, 1d trend, 96-bar channel): -184 R in six years at full costs (-30 R a year at 1 % risk), -69.5 R at half costs, PF 0.80. Next F4 (5m, 288-bar channel, -338 R) and F1 (5m, -718 R). Wider trend ATR (1d) is better than 4h or 1h in every pair of rows.
3. **Volume and what the costs take:** 127 signals a month on seven pairs at 15m/1d (96 taken with three slots), 369 at 5m/1d (280 taken), against 9.1 (7.5) for the 4h base. Cost per trade is 0.025 R at 1d trend (F1, F4, F5) and 0.07-0.14 R with a 4h or 1h trend ATR (F2, F3, F6, F7), against 0.021 R for BASE; with the gross edge at about zero the costs are the whole loss. 80-96 % of the fast trades exit on the 10-bar signal exit (50 minutes at 5m, 2.5 hours at 15m; F7 only 39 %, its tight stops end 61 %), median hold 2 h at 5m and 3-5 h at 15m.
4. **Account (f=0.30, pool all, net costs):** P(goal)/P(ruin) after 1 month: F5 0.0/27 %, F4 0.0/46 %, F1 0.0/92 %, others 85-100 % ruin; after 3 months F5 87 % ruin, all others 98-100 %; after 12 months 98-100 % ruin in every fast row (BASE 27/47 %). At f=0.10: month 1 ruin F5 0 %, F4 0 %, F1 7 %; 3 months F5 10 %, F4 32 %; 12 months F5 90 %, F4 100 % (half costs: F5 55 %, F4 88 %). BASE at f=0.10: 12 months 4.2/2 %. Median trades taken in the first month: F5 99, F4 153, F1 290, F3 331, against 6 for BASE.
5. **Periods and sides:** every fast row is negative in all three periods and on both sides (T1b), the losses are not concentrated in one regime.
6. **Caveats:** stops, break-even/keep/trail are managed per signal bar (at 5m that is the live 5-minute poll, but on candle extremes and with the stop-wins rule, no latency, no trail step of 0.1 ATR); fills at the bar close/stop price plus 5 bps slippage, no queueing, no order-rate limits or exchange fees tiers; funding is included but not re-checked; the live poll is not aligned to exact bar closes (the lab trades on the close of every signal bar, live acts at the next poll, up to a poll later); F3 and F7 were run at RISK 0.25 % because 1 % exceeded the 1.9x notional cap in 585 and 195 trades (rerun, no trade above the cap after); the bootstrap treats months as independent and starts empty; the 1h gate, 10-bar exit and lock are the live ones tuned for 4h.
7. **Data:** 5m signal bars per pair 210,240 in each 730-day window and 28,800 in each 100-day window; 15m 70,080 and 9,600; SOL and XRP miss 1,440 5m (480 15m) bars in the 2020-12 window (February and April 2022 archive months), see section 0.

---

## 0. What the lab assumes, what I adapted, verification
* **Adapted (lab only, all unset = today's behaviour):** `LAB_SIGNAL_WINDOW` (signal candles shown to the strategy, default 100) and the channel cap in `strategies.rs` follow it, needed for F4's 288-bar channel (the breakout strategy uses only the channel, the 10-bar exit, the trend EMA200/ATR and the trend close; the signal window feeds no other indicator it uses); `LAB_ONLY_BREAKOUT=1` (simulate only the breakout, its trades are independent of the other strategies') and `LAB_NO_GRID=1` (skip the trend_pullback buffer grid) because the grid made a run 15 times slower; the clock freeze `LAB_NOW_MS=1797260400000` as in the cadence study. Nothing else assumed an interval of 1h or more: the 1h gate and the hourly feed are read by time (closed hours at each bar close), the warm-up is 200 closed trend candles (so with a 1h trend 200 hours) and 35 signal bars, the trend candle still forming is rebuilt from signal bars (`partial_daily`, any interval), and the loader's filler windows are cut in time (97 four-hour bars = 388 h), not in bars, so they are the same for every row. With a 4h or 1h trend the stop is 1.5 x that interval's ATR, as the code does, and EMA200 is the trend interval's.
* **Verification:** F0 (4h/1d/96 with the new flags set) equals the breakout rows of `cout/C_A_M0_*` (itself equal to `sout/S_BASE0_*` and the old `pout/BASE_*`) in all five windows (195 / 223 / 243 / 34 / 22 trades, all columns identical); BASE total 666 trades +91.6 R in T1. Tests: `cargo +1.85 test --release` 353 passed, 0 failed, 1 ignored; clippy the same 3 warnings as before, none new.
* **Runtime (sum over the five windows, full-cost run, 4 runs in parallel, cached data):** F0 6 s, F1 72 s, F2 57 s, F3 54 s, F4 64 s, F5 304 s, F6 85 s, F7 19 s. Six years of 5m bars is feasible (about 1-2 minutes of CPU per row; the 15m download added about 1 minute per window).
* **Data gaps found in the cached archive (full months 2021-01..2022-11):**

```
5m BTCUSDT months 2021-01..2022-11 with a deficit: []
5m ETHUSDT months 2021-01..2022-11 with a deficit: []
5m BNBUSDT months 2021-01..2022-11 with a deficit: []
5m XRPUSDT months 2021-01..2022-11 with a deficit: [(2022, 2, 864), (2022, 4, 576)]
5m SOLUSDT months 2021-01..2022-11 with a deficit: [(2022, 2, 864), (2022, 4, 576)]
5m DOGEUSDT months 2021-01..2022-11 with a deficit: []
5m ADAUSDT months 2021-01..2022-11 with a deficit: []
15m BTCUSDT months 2021-01..2022-11 with a deficit: []
15m ETHUSDT months 2021-01..2022-11 with a deficit: []
15m BNBUSDT months 2021-01..2022-11 with a deficit: []
15m XRPUSDT months 2021-01..2022-11 with a deficit: [(2022, 2, 288), (2022, 4, 192)]
15m SOLUSDT months 2021-01..2022-11 with a deficit: [(2022, 2, 288), (2022, 4, 192)]
15m DOGEUSDT months 2021-01..2022-11 with a deficit: []
15m ADAUSDT months 2021-01..2022-11 with a deficit: []
```
* **Not verified:** live behaviour (latency, rate limits, partial fills, the 5-minute poll against exact closes), real fees tiers, funding on 300 trades a month, any parameter re-tuned for fast bars.

## T1. Trade statistics per row (7 pairs, live exit rules at LEVERAGE 2, five windows = 2,222 days, RISK 1 % (F3 and F7 at RISK 0.25 % because their tight stops exceeded the 1.9x notional cap at 1 %; R = ret / risk in both cases); costs 5 bps fee + 5 bps slippage per fill)

Months = 73.0 (2,222 days), years = 6.09. "Taken" = entries a three-slot book accepts when run through the whole history in time order. Exits: stop / signal exit / end of window (the lock sells half in place and is not an exit; the 2R target is off with the trailing stop).

| row | signal / trend / channel | trades | per month (7 pairs) | per month taken, 3 slots | win % | avg R | median R | PF | total R | R / yr | median / p90 hold h | exits stop / signal / end | median stop % | median first position x acct (f=0.30, cap 9.5) | cap > 1.9 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| F0 | BASE 4h/1d/96 | 666 | 9.1 | 7.5 | 66.1 | +0.137 | +0.04 | 1.68 | +91.6 | +15.0 | 32 / 112 | 79 % / 21 % / 0 % | 9.00 | 3.3 | 0 at 1 % -> 0 |
| F1 | 5m/1d/96 | 26902 | 368.5 | 279.7 | 28.7 | -0.027 | -0.06 | 0.60 | -718.2 | -118.0 | 2 / 4 | 4 % / 96 % / 0 % | 8.75 | 3.4 | 0 at 1 % -> 0 |
| F2 | 5m/4h/96 | 29289 | 401.2 | 294.5 | 29.1 | -0.067 | -0.16 | 0.62 | -1949.6 | -320.4 | 2 / 4 | 5 % / 95 % / 0 % | 3.30 | 9.1 | 0 at 1 % -> 0 |
| F3 | 5m/1h/96 | 33816 | 463.2 | 334.9 | 29.1 | -0.140 | -0.34 | 0.61 | -4740.0 | -779.0 | 2 / 4 | 18 % / 82 % / 0 % | 1.58 | 9.5 | 585 at 1 % -> 0 |
| F4 | 5m/1d/288 | 13698 | 187.6 | 151.0 | 31.7 | -0.025 | -0.06 | 0.66 | -338.1 | -55.6 | 2 / 4 | 5 % / 95 % / 0 % | 8.82 | 3.4 | 0 at 1 % -> 0 |
| F5 | 15m/1d/96 | 9308 | 127.5 | 96.1 | 37.7 | -0.020 | -0.07 | 0.80 | -184.0 | -30.2 | 5 / 12 | 12 % / 88 % / 0 % | 8.90 | 3.4 | 0 at 1 % -> 0 |
| F6 | 15m/4h/96 | 10780 | 147.7 | 106.8 | 38.6 | -0.044 | -0.19 | 0.83 | -472.0 | -77.6 | 4 / 12 | 20 % / 80 % / 0 % | 3.35 | 8.9 | 0 at 1 % -> 0 |
| F7 | 15m/1h/96 | 14073 | 192.8 | 140.1 | 36.0 | -0.109 | -0.43 | 0.77 | -1532.7 | -251.9 | 3 / 9 | 61 % / 39 % / 0 % | 1.64 | 9.5 | 195 at 1 % -> 0 |

### T1b. Periods and sides (avg R)

| row | 2020-12..22 | 2023-24 | 2025-26 | long | short | n long / short |
|---|---|---|---|---|---|---|
| F0 | +0.117 | +0.113 | +0.191 | +0.162 | +0.104 | 385 / 281 |
| F1 | -0.018 | -0.033 | -0.029 | -0.026 | -0.028 | 14134 / 12768 |
| F2 | -0.046 | -0.080 | -0.075 | -0.064 | -0.069 | 14153 / 15136 |
| F3 | -0.090 | -0.178 | -0.155 | -0.135 | -0.145 | 16575 / 17241 |
| F4 | -0.017 | -0.030 | -0.027 | -0.022 | -0.028 | 7297 / 6401 |
| F5 | -0.016 | -0.027 | -0.017 | -0.014 | -0.026 | 4878 / 4430 |
| F6 | -0.035 | -0.056 | -0.042 | -0.038 | -0.050 | 5306 / 5474 |
| F7 | -0.066 | -0.158 | -0.107 | -0.093 | -0.125 | 7072 / 7001 |

## T2. Costs (R units of the 1 % risk)

Costs are charged at the fills (fee on the notional, slippage in the fill price), so a trade list does not allow an exact recomputation of half costs (the stop and exit prices move with the slippage). Method: three full lab runs per row: full costs, half costs (2.5 + 2.5 bps), zero costs (gross, before fees and slippage; funding is included in all three). Costs in R = gross total R minus net total R of the same row.

| row | trades | gross total R (0 bps) | net total R (5+5) | costs total R | costs per trade R | net total R at half costs (2.5+2.5) | avg R full / half / gross | trades half vs full |
|---|---|---|---|---|---|---|---|---|
| F0 | 666 | +105.3 | +91.6 | 13.8 | 0.021 | +97.9 | +0.137 / +0.147 / +0.157 | 668 vs 666 |
| F1 | 26902 | -48.7 | -718.2 | 669.5 | 0.025 | -384.8 | -0.027 / -0.014 / -0.002 | 26898 vs 26902 |
| F2 | 29289 | +33.7 | -1949.6 | 1983.3 | 0.068 | -969.3 | -0.067 / -0.033 / +0.001 | 29285 vs 29289 |
| F3 | 33816 | +152.4 | -4740.0 | 4892.4 | 0.145 | -2356.1 | -0.140 / -0.070 / +0.005 | 33816 vs 33816 |
| F4 | 13698 | +0.2 | -338.1 | 338.3 | 0.025 | -169.9 | -0.025 / -0.012 / +0.000 | 13697 vs 13698 |
| F5 | 9308 | +47.1 | -184.0 | 231.1 | 0.025 | -69.5 | -0.020 / -0.007 / +0.005 | 9308 vs 9308 |
| F6 | 10780 | +260.0 | -472.0 | 732.0 | 0.068 | -112.0 | -0.044 / -0.010 / +0.024 | 10778 vs 10780 |
| F7 | 14073 | +452.6 | -1532.7 | 1985.3 | 0.141 | -564.2 | -0.109 / -0.040 / +0.032 | 14073 vs 14073 |

## T3. Account (start 54, goal 1000, ruin below 12, three slots, capm 9.5, month-block bootstrap, 2000 paths, pool all months 2021-01..2026-11)

Cell = P(goal) % / P(ruin) %, median end equity, after 1, 3 and 12 months. "Median trades in the first month" = trades a three-slot book takes in a calendar month starting empty (median over the 71 months of the pool), the bootstrap itself draws whole months.


**net costs (5+5 bps), f=0.30**

| row | 1 month | 3 months | 12 months | median trades taken in a month |
|---|---|---|---|---|
| F0 | 0.0 / 2, 49 | 2.1 / 17, 53 | 27.3 / 47, 22 | 6 |
| F1 | 0.0 / 92, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 290 |
| F2 | 0.0 / 100, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 295 |
| F3 | 1.8 / 98, 12 | 1.8 / 98, 12 | 1.8 / 98, 12 | 331 |
| F4 | 0.0 / 46, 15 | 0.0 / 98, 12 | 0.0 / 100, 12 | 153 |
| F5 | 0.0 / 27, 20 | 0.0 / 87, 12 | 0.1 / 100, 12 | 99 |
| F6 | 1.8 / 85, 11 | 2.2 / 98, 11 | 2.2 / 98, 11 | 105 |
| F7 | 1.8 / 97, 11 | 1.8 / 98, 11 | 1.8 / 98, 11 | 141 |

**net costs (5+5 bps), f=0.10**

| row | 1 month | 3 months | 12 months | median trades taken in a month |
|---|---|---|---|---|
| F0 | 0.0 / 0, 54 | 0.0 / 0, 63 | 4.2 / 2, 123 | 6 |
| F1 | 0.0 / 7, 26 | 0.0 / 94, 12 | 0.0 / 100, 12 | 290 |
| F2 | 0.0 / 81, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 295 |
| F3 | 0.0 / 98, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 331 |
| F4 | 0.0 / 0, 36 | 0.0 / 32, 16 | 0.0 / 100, 12 | 153 |
| F5 | 0.0 / 0, 41 | 0.0 / 10, 26 | 0.0 / 90, 12 | 99 |
| F6 | 0.0 / 29, 25 | 0.0 / 82, 12 | 0.1 / 100, 12 | 105 |
| F7 | 0.0 / 85, 12 | 0.1 / 100, 12 | 0.1 / 100, 12 | 141 |

**half costs (2.5+2.5 bps), f=0.30**

| row | 1 month | 3 months | 12 months | median trades taken in a month |
|---|---|---|---|---|
| F0 | 0.0 / 2, 49 | 2.5 / 16, 56 | 29.4 / 45, 35 | 6 |
| F1 | 0.0 / 59, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 290 |
| F2 | 1.8 / 97, 12 | 1.8 / 98, 12 | 1.8 / 98, 12 | 295 |
| F3 | 3.1 / 97, 11 | 3.1 / 97, 11 | 3.1 / 97, 11 | 331 |
| F4 | 0.0 / 22, 24 | 0.1 / 83, 12 | 0.1 / 100, 12 | 153 |
| F5 | 0.0 / 22, 30 | 0.7 / 70, 12 | 1.7 / 98, 12 | 99 |
| F6 | 1.8 / 76, 11 | 2.9 / 97, 11 | 2.9 / 97, 11 | 105 |
| F7 | 1.8 / 88, 11 | 1.9 / 98, 11 | 1.9 / 98, 11 | 141 |

**half costs (2.5+2.5 bps), f=0.10**

| row | 1 month | 3 months | 12 months | median trades taken in a month |
|---|---|---|---|---|
| F0 | 0.0 / 0, 54 | 0.0 / 0, 64 | 5.0 / 1, 131 | 6 |
| F1 | 0.0 / 0, 36 | 0.0 / 46, 13 | 0.0 / 100, 12 | 290 |
| F2 | 0.0 / 51, 12 | 0.0 / 98, 12 | 0.0 / 100, 12 | 295 |
| F3 | 0.0 / 97, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 331 |
| F4 | 0.0 / 0, 42 | 0.0 / 3, 28 | 0.0 / 88, 12 | 153 |
| F5 | 0.0 / 0, 47 | 0.0 / 1, 38 | 0.0 / 55, 12 | 99 |
| F6 | 0.0 / 21, 31 | 0.2 / 62, 12 | 0.8 / 97, 12 | 105 |
| F7 | 0.0 / 64, 12 | 0.5 / 96, 12 | 0.7 / 99, 12 | 141 |
