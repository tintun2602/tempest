# Stop cadence study: what the live 5-minute cadence gives (branch `lab-trades`, 2026-12-14)

## Summary (numbers from the scripts; no recommendation beyond the tables)

1. **Setup.** 7 pairs, k=1.5, the five windows of the stop study, live rules at LEVERAGE 2. Modes: M0 4h bars; M1 1h path; M2/M3 1h path with the ratchet at the 4h close; M4 5m path (live today); M5/M6 5m path with the ratchet at the 4h close (M6 also the add's stop at the 4h close). R = units of the first fill's risk. M0 and M1 reproduce the earlier `S_*` and `HS_*` runs exactly (trade lists and add logs, section 0).
2. **Base rules (A, no pyramid):** M0 +91.6 R, avg +0.137, PF 1.68, 24 m at f=0.30 37/57, at f=0.20 46/30. M4 (live cadence) +80.6 R, avg +0.112, PF 1.60, 24 m 34/62 (f=0.30) and 41/34 (f=0.20); M1 (1h) +82.8 R. Best: M0 = M2 = M5, with M4 about 11 R lower.
3. **Question 2 for the base rules: the 4h result is not an artefact.** A M5 (5m path, ratchet at the 4h close) gives 666 trades and +91.6 R, the same trades as M0 (666, +91.6); the account cells are equal (37/57 against 37/57 at f=0.30). With the stop level fixed inside the bar, resolving the order at 5 minutes cannot change whether it is hit. The whole difference to M4 comes from moving break-even/keep/trail inside the bar (live cadence), not from the path.
4. **Pyramid (B), live reference f=0.30:** M0 +158.1 R, 12 m 38/50, 24 m 44/55. M4 (live today) +70.4 R, 12 m 19/66, 24 m 23/75. M1 +113.3 R (28/59, 34/65). At f=0.20: M0 24 m 56/35, M4 29/53.
5. **Ordering of the pyramid rows by total R (f=0.30):** M0 +158.1 > M6 +122.9 > M3 +114.9 > M1 +113.3 > M2 +108.4 > M5 +75.4 > M4 +70.4. At live cadence (M4) the pyramid has LESS total R than no pyramid (+70.4 against +80.6); at 4h (M0) it has +66.6 R more.
6. **Question 2 for the pyramid: the 4h result does not survive the 5m path, except in one reading.** M5 (ratchet at 4h close, add's stop acts at once) +75.4 R, 24 m 23/74: the same as M4. Only M6 (the add's stop ALSO waits for the 4h close) gets near M0: +122.9 R, 12 m 29/60, 24 m 34/65; f=0.20 24 m 46/43 against M0 56/35. M6 is not what the live bot does: it leaves the add unprotected by the new stop until the bar closes.
7. **Why:** share of adds whose trade ends by a stop within 1 / 4 / 24 h after the add (f=0.30): M0 0 / 59 / 86 (4h bars cannot resolve under 4 h), M1 50 / 74 / 89, M4 60 / 79 / 91, M6 10 / 62 / 87 (C1). The pyramid's M0 gain depends on the add's stop not acting inside the bar in which the add is made.
8. **Slippage 0.10 % on stop exits (C3, f=0.30, 24 m):** A M0 34/60, A M4 31/65; B M0 38/60, B M4 17/82, B M6 28/71.
9. **History uncertainty (C4, 24 m, f=0.30; goal | ruin, points):** B M4 minus A M4 -10.0 [-26.2, +2.2] | +13.2 [+0.4, +28.6]; A M5 minus A M4 +2.8 [-2.6, +10.0] | -3.1 [-10.4, +2.6]; B M6 minus B M4 +9.0 [-4.1, +23.4] | -9.1 [-22.6, +4.7]; B M5 minus B M4 -1.1 [-5.6, +6.2]. Intervals are wide; the full table has 12 m and f=0.20.
10. **Caveats:** the 5m rows resolve the path on candle extremes with the rule 'the stop wins when one candle touches both a stop and a favourable level', the live bot polls the mark every 5 minutes and also trails in steps of at least 0.1 ATR (not modelled); adds are filled at the add level (or the candle open) not at the mark of the poll; 5m data has gaps (SOL and XRP, 1440 candles each in the 2020-12 window); caps are per slot; the lab runs at LEVERAGE 2; k, f and X are not re-chosen here but were chosen on the same history.

---

## 0. Code, verification and data

* **Flags (lab only; all unset = today's outputs):** `LAB_STOP_INTERVAL=1h|15m|5m` (alias `LAB_STOP_HOURLY=1` = `1h`): candles on which the path inside each 4h signal bar is resolved; `LAB_RATCHET=path|bar`; `LAB_ADD_STOP=now|bar`; `LAB_NOW_MS=<epoch ms>` (freezes the clock the window is counted back from, see below). 5m klines come from data.binance.vision (USDT perps, monthly archives) through the existing archive loader and cache in `SIM/cache`.
* **What happens inside one path candle**, in this order, for each open position (`simulate`, lab.rs): (1) exit test against the stop as it stood BEFORE the candle (the stop wins if the candle touches both the stop and anything favourable; a candle that opens through the stop fills at its open); partial take-profit as before; (2) if not stopped, the best price is updated with the candle's extreme (`best`); (3) ratchet: **path** sets the stop-driving extreme to `best` and applies break-even and the ladder at once, so break-even/keep/trail act from the NEXT candle; **bar** does this only on the last path candle of the 4h bar (from the best price since the last move), so the stop level is constant inside the bar; (4) add trigger test on this candle (its high/low reached the add level; filled at the level or the candle open; one add per candle; the S1 stop **now** applies from the next candle, **bar** keeps the old stop until the end of the bar's last candle, including an add made in that candle); (5) signal exits, entries, the daily-RSI lock and funding stay on the 4h bar close.
* **Consequence for 5m against 4h.** The initial stop and the exit tests are on the path in every mode. A 4h bar that touches both the stop and a favourable level counts as stopped (stop wins), although the order inside the bar may have been favourable first. At 5m the same rule only applies within a 5-minute candle, so with ratchet=path a break-even/keep/trail move can take effect before the later touch of the new stop; with ratchet=bar the stop cannot move inside the bar and the 5m path gives the same exits as the 4h bar (checked: A M2 = A M5 = M0 in trades and total R). For adds, the 4h lab only tests the add bar's range against the OLD stop; with the path resolved, an add and the pullback that stops its new stop can happen in the same bar.
* **Clock fix.** The window start (and with it the first 4h bar and the first trades of a window) moves with the time of day, because the lab counts back from the current wall clock. A fresh run at 16:xx UTC gave 242 instead of 243 trades in the 2020-12 window against the earlier 15:xx runs. I added `LAB_NOW_MS` and ran every cadence row with `LAB_NOW_MS=1797260400000` (2026-12-14T15:00:00Z, same 4h grid cell as the earlier runs). This also means the earlier studies are reproducible only inside the same 4h cell of the day; no earlier number is affected.
* **Verification: M0 and M1 against the earlier runs (rows `breakout`, 7 pairs, five windows):**

| cout run | compared with (sout) | trades per window | sum ret per window | identical (trade rows, all columns incl. held/refused; add logs for B) |
|---|---|---|---|---|
| C_A_M0 | S_BASE0 | 195 / 223 / 243 / 34 / 22 | 0.372805 / 0.250050 / 0.286883 / 0.031170 / -0.003160 | yes |
| C_A_M1 | HS_BASE0 | 204 / 236 / 264 / 40 / 22 | 0.356891 / 0.235006 / 0.223965 / 0.017378 / 0.007349 | yes |
| C_B30_M0 | S_B_k1.5_f0.30_X10 | 233 / 264 / 282 / 45 / 25 | 0.130723 / 0.181105 / 0.214890 / 0.031561 / 0.009757 | yes |
| C_B30_M1 | HS_B_k1.5_f0.30_X10 | 265 / 308 / 329 / 54 / 27 | 0.081216 / 0.118945 / 0.176798 / 0.020575 / 0.008208 | yes |
| C_B20_M0 | S_B_k1.5_f0.20_X10 | 234 / 272 / 282 / 45 / 25 | 0.150631 / 0.150920 / 0.214366 / 0.038008 / 0.009244 | yes |
| C_B20_M1 | HS_B_k1.5_f0.20_X10 | 268 / 320 / 329 / 55 / 27 | 0.096354 / 0.071279 / 0.176340 / 0.013491 / 0.007748 | yes |

* **Data:** 5m candles loaded per pair: 210,240 in each 730-day window and 28,800 in each 100-day window, as expected (730 x 288, 100 x 288), except SOLUSDT and XRPUSDT in the `LAB_END_DAYS_AGO=1464` window (2020-12 to 2022-12): 208,800 loaded, 1,440 (5 days) missing for each. In a 4h bar with no 5m candles the lab falls back to the bar itself; a bar with some candles uses those. Counts are in the `.log` files (`path candles loaded`). Download of the 238 monthly 5m files took about 2 minutes per window and pair set; runs are then 5-10 s.
* **Tests and lint (worktree, Rust 1.85):** `cargo +1.85 test --release`: 353 passed, 0 failed, 1 ignored (as before). `cargo +1.85 clippy --all-targets`: the same 3 warnings as before, none new. No new unit tests were added.
* **Not verified:** the live bot's behaviour itself; trail steps of at least 0.1 ATR; fills at the poll's mark; intra-candle order inside a 5m candle; funding/liquidation at 30x; 1m data. The add's stop is also not checked for the case where an add happens on the last candle of the bar under `LAB_ADD_STOP=bar` (it is applied at once, by construction).

## C1. Trade statistics per row (7 pairs, k=1.5, the five windows; R in units of the first fill's risk, RISK 1 %)

"Add stopped <= 1 / 4 / 24 h" = share of ALL adds whose trade ends by a stop (not a signal exit) within that many hours after the add candle closes. In M0 and M1 the exit time is a 4h-bar or 1h-candle close, so the 1 h and 4 h cells are coarse there.

| row | mode | trades | win % | avg R | PF | total R | worst | p1 | trades with add | add stopped <=1 / 4 / 24 h, % | median hold h |
|---|---|---|---|---|---|---|---|---|---|---|---|
| A M0 | M0 | 666 | 66.1 | +0.137 | 1.68 | +91.6 | -1.1 | -1.04 | 0 % | - | 32 |
| A M1 | M1 | 709 | 72.1 | +0.117 | 1.61 | +82.8 | -1.1 | -1.04 | 0 % | - | 28 |
| A M2 | M2 | 666 | 66.1 | +0.137 | 1.68 | +91.6 | -1.1 | -1.04 | 0 % | - | 31 |
| A M4 | M4 | 719 | 74.4 | +0.112 | 1.60 | +80.6 | -1.1 | -1.04 | 0 % | - | 25 |
| A M5 | M5 | 666 | 66.1 | +0.137 | 1.68 | +91.6 | -1.1 | -1.04 | 0 % | - | 30 |
| B f=0.30 M0 | M0 | 784 | 59.2 | +0.202 | 1.93 | +158.1 | -1.1 | -1.04 | 62 % | 0 / 59 / 86 | 20 |
| B f=0.30 M1 | M1 | 908 | 69.2 | +0.125 | 1.67 | +113.3 | -1.1 | -1.04 | 61 % | 50 / 74 / 89 | 13 |
| B f=0.30 M2 | M2 | 888 | 65.4 | +0.122 | 1.63 | +108.4 | -1.1 | -1.04 | 64 % | 50 / 75 / 89 | 14 |
| B f=0.30 M3 | M3 | 789 | 57.0 | +0.146 | 1.64 | +114.9 | -1.3 | -1.05 | 63 % | 11 / 64 / 87 | 17 |
| B f=0.30 M4 | M4 | 958 | 76.5 | +0.074 | 1.43 | +70.4 | -1.1 | -1.04 | 60 % | 60 / 79 / 91 | 12 |
| B f=0.30 M5 | M5 | 937 | 71.8 | +0.080 | 1.44 | +75.4 | -1.1 | -1.04 | 65 % | 60 / 79 / 91 | 12 |
| B f=0.30 M6 | M6 | 791 | 56.6 | +0.155 | 1.68 | +122.9 | -1.3 | -1.05 | 63 % | 10 / 62 / 87 | 16 |
| B f=0.20 M0 | M0 | 793 | 58.4 | +0.195 | 1.89 | +154.9 | -1.1 | -1.04 | 62 % | 0 / 60 / 87 | 20 |
| B f=0.20 M1 | M1 | 923 | 69.0 | +0.112 | 1.60 | +103.4 | -1.1 | -1.04 | 61 % | 51 / 75 / 91 | 13 |
| B f=0.20 M2 | M2 | 903 | 65.3 | +0.110 | 1.57 | +99.4 | -1.1 | -1.04 | 65 % | 51 / 76 / 90 | 13 |
| B f=0.20 M3 | M3 | 799 | 56.2 | +0.129 | 1.56 | +103.3 | -1.3 | -1.05 | 63 % | 11 / 64 / 88 | 17 |
| B f=0.20 M4 | M4 | 964 | 76.3 | +0.074 | 1.43 | +71.0 | -1.1 | -1.04 | 60 % | 62 / 81 / 92 | 12 |
| B f=0.20 M5 | M5 | 943 | 71.7 | +0.080 | 1.45 | +75.9 | -1.1 | -1.04 | 65 % | 62 / 81 / 92 | 12 |
| B f=0.20 M6 | M6 | 798 | 55.8 | +0.148 | 1.64 | +118.4 | -1.3 | -1.05 | 63 % | 10 / 63 / 88 | 16 |

Modes: **M0** 4h bars (lab as is); **M1** 1h path, ratchet path, add stop now; **M2** 1h path, ratchet bar, add stop now; **M3** 1h path, ratchet bar, add stop bar; **M4** 5m path, ratchet path, add stop now (live today); **M5** 5m path, ratchet bar, add stop now; **M6** 5m path, ratchet bar, add stop bar


## C2. Account level (start 54, goal 1000, ruin below 12, 3 slots, capm 9.5, month-block bootstrap, 2000 paths, same draws for every row)

Cell = P(goal) % / P(ruin) %, median end equity. A rows are shown at f=0.20 and f=0.30; B rows at the f they were run with (the lab flags depend on f).


### Pool all

| row | f | 12 m | 24 m |
|---|---|---|---|
| A M0 | 0.20 | 22 / 21, 123 | 46 / 30, 255 |
| A M0 | 0.30 | 27 / 47, 22 | 37 / 57, 12 |
| A M1 | 0.20 | 21 / 22, 119 | 45 / 32, 223 |
| A M1 | 0.30 | 27 / 50, 13 | 37 / 59, 11 |
| A M2 | 0.20 | 22 / 21, 123 | 46 / 30, 253 |
| A M2 | 0.30 | 27 / 48, 21 | 37 / 57, 12 |
| A M4 | 0.20 | 20 / 24, 105 | 41 / 34, 160 |
| A M4 | 0.30 | 25 / 51, 12 | 34 / 62, 11 |
| A M5 | 0.20 | 22 / 21, 123 | 46 / 30, 253 |
| A M5 | 0.30 | 27 / 48, 21 | 37 / 57, 12 |
| B f=0.30 M0 | 0.30 | 38 / 50, 12 | 44 / 55, 12 |
| B f=0.30 M1 | 0.30 | 28 / 59, 11 | 34 / 65, 11 |
| B f=0.30 M2 | 0.30 | 25 / 62, 11 | 30 / 68, 11 |
| B f=0.30 M3 | 0.30 | 27 / 59, 12 | 33 / 65, 11 |
| B f=0.30 M4 | 0.30 | 19 / 66, 11 | 23 / 75, 11 |
| B f=0.30 M5 | 0.30 | 19 / 66, 11 | 23 / 74, 11 |
| B f=0.30 M6 | 0.30 | 29 / 60, 12 | 34 / 65, 11 |
| B f=0.20 M0 | 0.20 | 37 / 28, 164 | 56 / 35, 405 |
| B f=0.20 M1 | 0.20 | 25 / 30, 89 | 44 / 41, 96 |
| B f=0.20 M2 | 0.20 | 23 / 33, 71 | 40 / 44, 52 |
| B f=0.20 M3 | 0.20 | 24 / 33, 76 | 42 / 44, 64 |
| B f=0.20 M4 | 0.20 | 16 / 38, 38 | 29 / 53, 12 |
| B f=0.20 M5 | 0.20 | 17 / 39, 37 | 29 / 53, 12 |
| B f=0.20 M6 | 0.20 | 29 / 33, 82 | 46 / 43, 86 |

### Pool 2023+

| row | f | 12 m | 24 m |
|---|---|---|---|
| A M0 | 0.20 | 25 / 19, 147 | 52 / 26, 373 |
| A M0 | 0.30 | 30 / 46, 30 | 41 / 54, 12 |
| A M1 | 0.20 | 24 / 20, 144 | 51 / 28, 357 |
| A M1 | 0.30 | 30 / 49, 16 | 40 / 56, 11 |
| A M2 | 0.20 | 25 / 20, 147 | 52 / 26, 371 |
| A M2 | 0.30 | 30 / 46, 29 | 41 / 54, 12 |
| A M4 | 0.20 | 23 / 22, 129 | 47 / 30, 266 |
| A M4 | 0.30 | 28 / 50, 12 | 37 / 58, 11 |
| A M5 | 0.20 | 25 / 20, 147 | 52 / 26, 371 |
| A M5 | 0.30 | 30 / 46, 29 | 41 / 54, 12 |
| B f=0.30 M0 | 0.30 | 32 / 57, 12 | 37 / 62, 11 |
| B f=0.30 M1 | 0.30 | 22 / 66, 11 | 26 / 72, 11 |
| B f=0.30 M2 | 0.30 | 20 / 68, 11 | 24 / 75, 11 |
| B f=0.30 M3 | 0.30 | 24 / 65, 11 | 27 / 72, 11 |
| B f=0.30 M4 | 0.30 | 17 / 70, 11 | 20 / 79, 11 |
| B f=0.30 M5 | 0.30 | 17 / 69, 11 | 21 / 77, 11 |
| B f=0.30 M6 | 0.30 | 23 / 67, 11 | 26 / 73, 11 |
| B f=0.20 M0 | 0.20 | 31 / 34, 100 | 48 / 43, 80 |
| B f=0.20 M1 | 0.20 | 17 / 39, 44 | 31 / 53, 12 |
| B f=0.20 M2 | 0.20 | 16 / 40, 36 | 28 / 56, 12 |
| B f=0.20 M3 | 0.20 | 20 / 42, 39 | 34 / 54, 12 |
| B f=0.20 M4 | 0.20 | 15 / 45, 25 | 24 / 60, 12 |
| B f=0.20 M5 | 0.20 | 14 / 43, 27 | 25 / 58, 12 |
| B f=0.20 M6 | 0.20 | 22 / 43, 37 | 35 / 54, 12 |


## C3. Extra slippage of 0.10 % of price on every stop exit (pool all, main cells)

| row | f | avg R | total R | 12 m | 24 m | 24 m without slippage |
|---|---|---|---|---|---|---|
| A M0 | 0.20 | +0.129 | +85.7 | 20 / 23, 107 | 42 / 33, 178 | 46 / 30, 255 |
| A M0 | 0.30 | +0.129 | +85.7 | 25 / 50, 12 | 34 / 60, 11 | 37 / 57, 12 |
| A M1 | 0.20 | +0.108 | +76.5 | 19 / 25, 102 | 41 / 36, 147 | 45 / 32, 223 |
| A M1 | 0.30 | +0.108 | +76.5 | 24 / 53, 12 | 33 / 62, 11 | 37 / 59, 11 |
| A M2 | 0.20 | +0.129 | +85.7 | 20 / 23, 107 | 42 / 33, 178 | 46 / 30, 253 |
| A M2 | 0.30 | +0.129 | +85.7 | 25 / 50, 12 | 34 / 60, 11 | 37 / 57, 12 |
| A M4 | 0.20 | +0.103 | +74.2 | 17 / 26, 89 | 37 / 38, 98 | 41 / 34, 160 |
| A M4 | 0.30 | +0.103 | +74.2 | 23 / 54, 12 | 31 / 65, 11 | 34 / 62, 11 |
| A M5 | 0.20 | +0.129 | +85.7 | 20 / 23, 107 | 42 / 33, 178 | 46 / 30, 253 |
| A M5 | 0.30 | +0.129 | +85.7 | 25 / 50, 12 | 34 / 60, 11 | 37 / 57, 12 |
| B f=0.30 M0 | 0.30 | +0.183 | +143.7 | 33 / 56, 12 | 38 / 60, 11 | 44 / 55, 12 |
| B f=0.30 M1 | 0.30 | +0.106 | +96.5 | 23 / 66, 11 | 27 / 71, 11 | 34 / 65, 11 |
| B f=0.30 M2 | 0.30 | +0.103 | +91.6 | 20 / 69, 11 | 24 / 75, 11 | 30 / 68, 11 |
| B f=0.30 M3 | 0.30 | +0.127 | +99.9 | 23 / 64, 11 | 28 / 71, 11 | 33 / 65, 11 |
| B f=0.30 M4 | 0.30 | +0.055 | +52.7 | 14 / 72, 11 | 17 / 82, 11 | 23 / 75, 11 |
| B f=0.30 M5 | 0.30 | +0.061 | +57.5 | 13 / 73, 11 | 17 / 81, 11 | 23 / 74, 11 |
| B f=0.30 M6 | 0.30 | +0.136 | +107.8 | 25 / 65, 11 | 28 / 71, 11 | 34 / 65, 11 |
| B f=0.20 M0 | 0.20 | +0.176 | +139.4 | 32 / 33, 101 | 50 / 40, 130 | 56 / 35, 405 |
| B f=0.20 M1 | 0.20 | +0.092 | +85.1 | 20 / 38, 47 | 34 / 50, 12 | 44 / 41, 96 |
| B f=0.20 M2 | 0.20 | +0.090 | +81.2 | 17 / 40, 37 | 30 / 54, 12 | 40 / 44, 52 |
| B f=0.20 M3 | 0.20 | +0.109 | +87.0 | 20 / 39, 45 | 34 / 52, 12 | 42 / 44, 64 |
| B f=0.20 M4 | 0.20 | +0.054 | +52.1 | 11 / 47, 17 | 19 / 65, 12 | 29 / 53, 12 |
| B f=0.20 M5 | 0.20 | +0.060 | +56.9 | 12 / 47, 17 | 21 / 64, 12 | 29 / 53, 12 |
| B f=0.20 M6 | 0.20 | +0.128 | +102.1 | 25 / 40, 43 | 38 / 52, 12 | 46 / 43, 86 |


## C4. Double bootstrap of the differences (pool all months 2021-01..2026-11, capm 9.5, 3 slots)

Outer: 120 resamples of the calendar months (an alternative history); inner: 500 month-block paths on each, same draws for both rows. Cell = median [2.5 %, 97.5 %] of (first row minus second row) in percentage points, and the share of resamples where the first row is ahead in P(goal). A M6 = A M5 (the add stop does not exist without a pyramid). Both rows of a pair are run at the same f.

| f | first row | second row | horizon | difference in P(goal) | ahead | difference in P(ruin) |
|---|---|---|---|---|---|---|
| 0.30 | B f=0.30 M4 | A M4 | 24 m | -10.0 [-26.2, +2.2] | 5 % | +13.2 [+0.4, +28.6] |
| 0.30 | B f=0.30 M4 | A M4 | 12 m | -5.1 [-17.6, +5.2] | 12 % | +15.7 [+2.4, +28.0] |
| 0.30 | B f=0.30 M5 | A M5 | 24 m | -14.2 [-31.4, -1.2] | 2 % | +18.4 [+4.0, +33.5] |
| 0.30 | B f=0.30 M5 | A M5 | 12 m | -7.7 [-21.6, +2.8] | 6 % | +18.9 [+6.8, +31.8] |
| 0.30 | B f=0.30 M6 | A M5 | 24 m | -4.3 [-17.6, +6.6] | 28 % | +8.4 [-3.4, +23.8] |
| 0.30 | B f=0.30 M6 | A M5 | 12 m | +1.2 [-8.8, +11.4] | 57 % | +11.4 [+0.8, +24.4] |
| 0.30 | A M5 | A M4 | 24 m | +2.8 [-2.6, +10.0] | 80 % | -3.1 [-10.4, +2.6] |
| 0.30 | A M5 | A M4 | 12 m | +1.2 [-2.2, +8.5] | 72 % | -3.2 [-8.8, +2.2] |
| 0.30 | B f=0.30 M5 | B f=0.30 M4 | 24 m | -1.1 [-5.6, +6.2] | 38 % | +1.1 [-6.4, +5.8] |
| 0.30 | B f=0.30 M5 | B f=0.30 M4 | 12 m | -1.0 [-5.2, +5.2] | 36 % | +1.3 [-5.6, +5.0] |
| 0.30 | B f=0.30 M6 | B f=0.30 M4 | 24 m | +9.0 [-4.1, +23.4] | 87 % | -9.1 [-22.6, +4.7] |
| 0.30 | B f=0.30 M6 | B f=0.30 M4 | 12 m | +8.4 [-5.2, +23.2] | 90 % | -6.8 [-21.4, +7.0] |
| 0.20 | B f=0.20 M4 | A M4 | 24 m | -11.9 [-33.8, +4.6] | 8 % | +20.9 [+4.0, +35.8] |
| 0.20 | B f=0.20 M4 | A M4 | 12 m | -3.6 [-15.2, +8.0] | 26 % | +16.8 [+3.6, +29.8] |
| 0.20 | B f=0.20 M5 | A M5 | 24 m | -16.9 [-35.4, -0.6] | 2 % | +24.5 [+8.0, +42.0] |
| 0.20 | B f=0.20 M5 | A M5 | 12 m | -5.0 [-17.4, +5.4] | 16 % | +19.2 [+7.6, +34.2] |
| 0.20 | B f=0.20 M6 | A M5 | 24 m | -0.1 [-24.8, +13.1] | 49 % | +12.4 [-1.2, +32.2] |
| 0.20 | B f=0.20 M6 | A M5 | 12 m | +6.8 [-7.7, +19.4] | 81 % | +12.0 [+2.6, +26.2] |
| 0.20 | A M5 | A M4 | 24 m | +2.9 [-3.8, +11.4] | 79 % | -2.8 [-10.4, +4.2] |
| 0.20 | A M5 | A M4 | 12 m | +1.6 [-2.4, +8.0] | 71 % | -2.2 [-7.4, +4.2] |
| 0.20 | B f=0.20 M5 | B f=0.20 M4 | 24 m | -1.2 [-7.2, +9.0] | 42 % | +1.4 [-7.6, +7.4] |
| 0.20 | B f=0.20 M5 | B f=0.20 M4 | 12 m | -0.7 [-4.6, +5.4] | 38 % | +1.0 [-5.0, +5.4] |
| 0.20 | B f=0.20 M6 | B f=0.20 M4 | 24 m | +15.0 [-4.5, +34.0] | 89 % | -10.0 [-28.2, +10.1] |
| 0.20 | B f=0.20 M6 | B f=0.20 M4 | 12 m | +10.8 [-2.8, +28.2] | 91 % | -5.2 [-19.8, +11.0] |


## Main account table (pool all, f=0.20 and f=0.30, P(goal) / P(ruin), median end equity)

| row | f | 12 m | 24 m |
|---|---|---|---|
| A M0 | 0.20 | 22/21 (median 123) | 46/30 (median 255) |
| A M0 | 0.30 | 27/47 (median 22) | 37/57 (median 12) |
| A M1 | 0.20 | 21/22 (median 119) | 45/32 (median 223) |
| A M1 | 0.30 | 27/50 (median 13) | 37/59 (median 11) |
| A M2 | 0.20 | 22/21 (median 123) | 46/30 (median 253) |
| A M2 | 0.30 | 27/48 (median 21) | 37/57 (median 12) |
| A M4 | 0.20 | 20/24 (median 105) | 41/34 (median 160) |
| A M4 | 0.30 | 25/51 (median 12) | 34/62 (median 11) |
| A M5 | 0.20 | 22/21 (median 123) | 46/30 (median 253) |
| A M5 | 0.30 | 27/48 (median 21) | 37/57 (median 12) |
| B f=0.30 M0 | 0.30 | 38/50 (median 12) | 44/55 (median 12) |
| B f=0.30 M1 | 0.30 | 28/59 (median 11) | 34/65 (median 11) |
| B f=0.30 M2 | 0.30 | 25/62 (median 11) | 30/68 (median 11) |
| B f=0.30 M3 | 0.30 | 27/59 (median 12) | 33/65 (median 11) |
| B f=0.30 M4 | 0.30 | 19/66 (median 11) | 23/75 (median 11) |
| B f=0.30 M5 | 0.30 | 19/66 (median 11) | 23/74 (median 11) |
| B f=0.30 M6 | 0.30 | 29/60 (median 12) | 34/65 (median 11) |
| B f=0.20 M0 | 0.20 | 37/28 (median 164) | 56/35 (median 405) |
| B f=0.20 M1 | 0.20 | 25/30 (median 89) | 44/41 (median 96) |
| B f=0.20 M2 | 0.20 | 23/33 (median 71) | 40/44 (median 52) |
| B f=0.20 M3 | 0.20 | 24/33 (median 76) | 42/44 (median 64) |
| B f=0.20 M4 | 0.20 | 16/38 (median 38) | 29/53 (median 12) |
| B f=0.20 M5 | 0.20 | 17/39 (median 37) | 29/53 (median 12) |
| B f=0.20 M6 | 0.20 | 29/33 (median 82) | 46/43 (median 86) |

## Files

* Report `docs/lab-2026-12-10/cadence_report.md`; scripts `c_run.sh`, `c_runjobs.py`, `c_an.py`, `c_dbl.py`, `c_verify.py`, `c_report.py` (reuse `s_lib.py`, `sload.py`, `simlib54.py`); data in `SIM/cout/` (`SIM` = `/tmp/claude-0/s/992696304241/scratchpad/labsim`, not committed).
