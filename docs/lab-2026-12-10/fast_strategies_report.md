# Mean reversion and trend pullback on fast candles: lab study (branch `lab-trades`, 2026-12-14)

## Summary (numbers from the scripts; no recommendation beyond the tables)

1. **No row is positive after costs, at full or at half costs.** Net avg R per trade at 5+5 bps: mean reversion (MR) -0.023 (5m/1d), -0.029 (15m/1d), -0.053 to -0.127 with a 4h or 1h trend; trend pullback (PB) -0.096 to -0.272. The breakout live now (F1, 5m/1d) is -0.027, the 4h base F0 +0.137. Half costs: the best MR rows are -0.011 (5m/1d) and -0.017 (15m/1d), the best PB -0.052 (5m/4h); nothing reaches zero. Because no row is positive, the interval, slippage and double-bootstrap checks asked for are not applicable.
2. **Before costs** the 5m/1d MR rows are flat (+0.001 and +0.002 R a trade, same as the breakout's -0.002); MR with a 4h or 1h trend shows a small gross edge (+0.005 to +0.016 R) that costs of 0.066-0.138 R a trade exceed 4-12 times. Costs per trade are 0.024-0.025 R at a 1d trend (as for the breakout), 0.064-0.066 at 4h, 0.133-0.138 at 1h; PB 0.086-0.269 R (its stops are swing lows/highs, much tighter).
3. **Volume:** MR 5m/1d 312 signals a month (220 taken with three slots), 15m/1d 113 (80); PB 5m/1d 76 (52). The 4h breakout has 9.1 (7.5). Median hold 3 h (5m) / 9 h (15m) for MR; 96 % (5m) and 85 % (15m) of MR trades end on the signal exit.
4. **1h RSI gate:** it barely touches mean reversion: with the gate off the 5m/1d row has 22,819 trades instead of 22,749 and the same total (-530.1 against -529.2 R); all MR gate/no-gate pairs differ by less than 0.6 % in trades and 0.4 % in total R. A long MR entry needs the signal RSI under 30 and the gate only blocks longs when the 1h RSI is over 75; a short needs the RSI over 70 and the gate only blocks shorts when the 1h RSI is under 25: the conditions rarely meet.
5. **Account (f=0.30, net costs):** 1 month ruin MR 5m/1d 85 %, 15m/1d 69 %, PB 5m/1d 54 %, PB 15m/1d 45 %; after 3 months 88-100 %; after 12 months 98-100 % in every row (F1 92 / 100 / 100 %, F0 2 / 17 / 47 %). At f=0.10: month-1 ruin MR 5m/1d 7 %, MR 15m/1d 4 %, PB 15m/1d 10 %; 3 months MR 15m/1d 35 %, PB 15m/1d 46 %, MR 5m/1d 76 %; 12 months 97-100 % (F0 2 %). Half costs at f=0.10, 12 months: MR 15m/1d 89 % ruin, F1 100 %, F0 1 %. Trades taken in the first month: MR 5m/1d 218, MR 15m/1d 80, PB 5m/1d 59, against 6 for F0.
6. **Result is negative in all periods and both sides** (T1b), as for the breakout.
7. **Caveats:** rules were tuned on 4h; stops managed per signal bar on candle extremes (stop wins ties), fills at bar prices plus slippage, no latency, 5 bps fee + 5 bps slippage per fill (half-cost rows are reruns); the pullback uses its own swing-low/high stop, NOT 1.5 x ATR (strategy.rs), so its stops are tight: it exceeded the 1.9x notional cap at RISK 0.25 % in 55 / 248 / 939 (5m) and 32 / 128 / 416 (15m) trades for 1d / 4h / 1h trend (its R is understated for those trades; still deeply negative, PF 0.50-0.68); the bootstrap treats months as independent.

---

## 0. Setup and verification
* **Switch:** `LAB_ONLY=<strategy name>` (alias `LAB_ONLY_BREAKOUT=1` = `LAB_ONLY=breakout`) simulates one strategy; `LAB_NO_GRID=1` skips the buffer grid; clock frozen with `LAB_NOW_MS=1797260400000`. Rows: mean_reversion and trend_pullback at 5m/15m signal with 1d/4h/1h trend (M5d, M5h4, M5h1, M15d, M15h4, M15h1; P5d ... P15h1), mean reversion also with the gate off (`...n`, `ENTRY_RSI_1H=0`). Live exit machinery as in `run3.sh` (break-even +2.5 %, keep 15 % from +2.5 %, trail 2 ATR, lock 15/50, 1h gate 25 unless stated, 10-bar signal exit is the BREAKOUT's; mean reversion exits on RSI 60 / 40, pullback on its own exit rules). Seven pairs, five windows (2,222 days), RISK 1 %, rows with a trade above the 1.9x cap rerun at 0.25 % (`r` files).
* **Verification:** F0 and F1 (rows taken from `fout5`) are reproduced exactly by the new switch: `LAB_ONLY=breakout` runs of 4h/1d and 5m/1d equal `fout5/F0_*` and `fout5/F1_*` in all five windows (195 / 223 / 243 / 34 / 22 and 9,202 / 8,743 / 8,585 / 1,335 / 1,092 trades, all columns identical); F0 equals the earlier BASE chain. Signal bars per pair: as in the fast study (5m 210,240 per 730-day window and 28,800 per 100-day window, 15m 70,080 and 9,600; SOL and XRP miss 1,440 / 480 bars in the 2020-12 window). Tests 353 passed, 0 failed, 1 ignored; clippy the same 3 warnings, none new.
* **Not verified:** live behaviour (latency, rate limits, partial fills, the poll against exact closes), parameters re-tuned for fast bars, the pullback's tight-stop rows beyond the cap rerun.

## T1. Trade statistics per row (7 pairs, live exit rules at LEVERAGE 2, five windows = 2,222 days, RISK 1 % (rows with a trade above the 1.9x notional cap at 1 % were rerun at 0.25 %, see column cap; R = ret / risk); costs 5 bps fee + 5 bps slippage per fill)

Months = 73.0 (2,222 days), years = 6.09. "Taken" = entries a three-slot book accepts when run through the whole history in time order. Exits: stop / signal exit / end of window (the lock sells half in place and is not an exit; the 2R target is off with the trailing stop).

| row | signal / trend / channel | trades | per month (7 pairs) | per month taken, 3 slots | win % | avg R | median R | PF | total R | R / yr | median / p90 hold h | exits stop / signal / end | median stop % | median first position x acct (f=0.30, cap 9.5) | cap > 1.9 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| F0 | BREAKOUT 4h/1d (base) | 666 | 9.1 | 7.5 | 66.1 | +0.137 | +0.04 | 1.68 | +91.6 | +15.0 | 32 / 112 | 79 % / 21 % / 0 % | 9.00 | 3.3 | 0 at 1 % -> 0 |
| F1 | BREAKOUT 5m/1d (live now) | 26902 | 368.5 | 279.7 | 28.7 | -0.027 | -0.06 | 0.60 | -718.2 | -118.0 | 2 / 4 | 4 % / 96 % / 0 % | 8.75 | 3.4 | 0 at 1 % -> 0 |
| M5d | MR 5m/1d | 22749 | 311.6 | 220.4 | 59.5 | -0.023 | +0.02 | 0.68 | -529.2 | -87.0 | 3 / 8 | 4 % / 96 % / 0 % | 8.79 | 3.4 | 0 at 1 % -> 0 |
| M5dn | MR 5m/1d no 1h gate | 22819 | 312.6 | 220.9 | 59.5 | -0.023 | +0.02 | 0.68 | -530.1 | -87.1 | 3 / 8 | 4 % / 96 % / 0 % | 8.79 | 3.4 | 0 at 1 % -> 0 |
| M5h4 | MR 5m/4h | 23770 | 325.6 | 231.0 | 59.3 | -0.061 | +0.05 | 0.67 | -1446.7 | -237.8 | 3 / 7 | 14 % / 86 % / 0 % | 3.37 | 8.9 | 0 at 1 % -> 0 |
| M5h4n | MR 5m/4h no 1h gate | 23873 | 327.0 | 231.8 | 59.4 | -0.061 | +0.05 | 0.67 | -1447.2 | -237.9 | 3 / 7 | 14 % / 86 % / 0 % | 3.37 | 8.9 | 0 at 1 % -> 0 |
| M5h1 | MR 5m/1h | 24897 | 341.0 | 257.0 | 55.4 | -0.127 | +0.08 | 0.64 | -3154.1 | -518.4 | 2 / 5 | 34 % / 66 % / 0 % | 1.66 | 9.5 | 396 at 1 % -> 0 |
| M5h1n | MR 5m/1h no 1h gate | 25042 | 343.0 | 258.0 | 55.4 | -0.126 | +0.08 | 0.64 | -3166.2 | -520.4 | 2 / 5 | 34 % / 66 % / 0 % | 1.66 | 9.5 | 397 at 1 % -> 0 |
| M15d | MR 15m/1d | 8220 | 112.6 | 79.7 | 64.6 | -0.029 | +0.04 | 0.76 | -239.6 | -39.4 | 9 / 22 | 15 % / 85 % / 0 % | 8.91 | 3.4 | 0 at 1 % -> 0 |
| M15dn | MR 15m/1d no 1h gate | 8222 | 112.6 | 79.7 | 64.6 | -0.029 | +0.04 | 0.76 | -240.5 | -39.5 | 9 / 22 | 15 % / 85 % / 0 % | 8.91 | 3.4 | 0 at 1 % -> 0 |
| M15h4 | MR 15m/4h | 8792 | 120.4 | 88.3 | 62.9 | -0.053 | +0.10 | 0.81 | -464.5 | -76.3 | 7 / 17 | 34 % / 66 % / 0 % | 3.44 | 8.7 | 0 at 1 % -> 0 |
| M15h4n | MR 15m/4h no 1h gate | 8796 | 120.5 | 88.3 | 62.9 | -0.053 | +0.10 | 0.81 | -466.1 | -76.6 | 7 / 17 | 34 % / 66 % / 0 % | 3.44 | 8.7 | 0 at 1 % -> 0 |
| M15h1 | MR 15m/1h | 7971 | 109.2 | 90.1 | 47.8 | -0.117 | -0.26 | 0.75 | -931.7 | -153.1 | 4 / 11 | 59 % / 41 % / 0 % | 1.71 | 9.5 | 118 at 1 % -> 0 |
| M15h1n | MR 15m/1h no 1h gate | 7974 | 109.2 | 90.1 | 47.9 | -0.117 | -0.26 | 0.75 | -932.3 | -153.2 | 4 / 11 | 59 % / 41 % / 0 % | 1.71 | 9.5 | 118 at 1 % -> 0 |
| P5d | PB 5m/1d | 5531 | 75.8 | 52.4 | 29.5 | -0.096 | -0.06 | 0.62 | -531.8 | -87.4 | 3 / 68 | 40 % / 60 % / 0 % | 7.39 | 4.1 | 296 at 1 % -> 55 |
| P5h4 | PB 5m/4h | 15343 | 210.2 | 141.7 | 23.6 | -0.128 | -0.19 | 0.66 | -1958.0 | -321.8 | 2 / 28 | 34 % / 66 % / 0 % | 2.80 | 9.5 | 1368 at 1 % -> 248 |
| P5h1 | PB 5m/1h | 30986 | 424.4 | 315.1 | 18.4 | -0.266 | -0.36 | 0.50 | -8234.4 | -1353.4 | 1 / 10 | 38 % / 62 % / 0 % | 1.35 | 9.5 | 5914 at 1 % -> 939 |
| P15d | PB 15m/1d | 3702 | 50.7 | 35.2 | 37.8 | -0.097 | -0.06 | 0.63 | -360.6 | -59.3 | 8 / 93 | 49 % / 51 % / 0 % | 7.70 | 3.9 | 144 at 1 % -> 32 |
| P15h4 | PB 15m/4h | 8992 | 123.2 | 89.9 | 28.9 | -0.128 | -0.22 | 0.68 | -1149.8 | -189.0 | 4 / 35 | 44 % / 56 % / 0 % | 2.86 | 9.5 | 697 at 1 % -> 128 |
| P15h1 | PB 15m/1h | 15767 | 216.0 | 175.7 | 21.7 | -0.272 | -0.44 | 0.54 | -4290.0 | -705.1 | 2 / 12 | 53 % / 47 % / 0 % | 1.22 | 9.5 | 3059 at 1 % -> 416 |

### T1b. Periods and sides (avg R)

| row | 2020-12..22 | 2023-24 | 2025-26 | long | short | n long / short |
|---|---|---|---|---|---|---|
| F0 | +0.117 | +0.113 | +0.191 | +0.162 | +0.104 | 385 / 281 |
| F1 | -0.018 | -0.033 | -0.029 | -0.026 | -0.028 | 14134 / 12768 |
| M5d | -0.010 | -0.027 | -0.033 | -0.019 | -0.028 | 11762 / 10987 |
| M5dn | -0.010 | -0.027 | -0.033 | -0.019 | -0.028 | 11808 / 11011 |
| M5h4 | -0.040 | -0.067 | -0.077 | -0.053 | -0.068 | 11276 / 12494 |
| M5h4n | -0.040 | -0.067 | -0.076 | -0.053 | -0.068 | 11345 / 12528 |
| M5h1 | -0.086 | -0.141 | -0.156 | -0.130 | -0.124 | 11996 / 12901 |
| M5h1n | -0.086 | -0.141 | -0.156 | -0.129 | -0.124 | 12099 / 12943 |
| M15d | -0.020 | -0.021 | -0.047 | -0.020 | -0.039 | 4330 / 3890 |
| M15dn | -0.020 | -0.022 | -0.047 | -0.021 | -0.039 | 4332 / 3890 |
| M15h4 | -0.045 | -0.045 | -0.071 | -0.039 | -0.065 | 4191 / 4601 |
| M15h4n | -0.045 | -0.045 | -0.071 | -0.040 | -0.065 | 4194 / 4602 |
| M15h1 | -0.094 | -0.118 | -0.142 | -0.132 | -0.103 | 3808 / 4163 |
| M15h1n | -0.094 | -0.118 | -0.142 | -0.132 | -0.103 | 3810 / 4164 |
| P5d | -0.065 | -0.114 | -0.109 | -0.123 | -0.061 | 3145 / 2386 |
| P5h4 | -0.101 | -0.170 | -0.113 | -0.137 | -0.119 | 7378 / 7965 |
| P5h1 | -0.213 | -0.318 | -0.268 | -0.273 | -0.260 | 14521 / 16465 |
| P15d | -0.064 | -0.142 | -0.079 | -0.123 | -0.065 | 2077 / 1625 |
| P15h4 | -0.099 | -0.142 | -0.146 | -0.146 | -0.111 | 4260 / 4732 |
| P15h1 | -0.172 | -0.335 | -0.313 | -0.273 | -0.271 | 7393 / 8374 |

## T2. Costs (R units of the 1 % risk)

Costs are charged at the fills (fee on the notional, slippage in the fill price), so a trade list does not allow an exact recomputation of half costs (the stop and exit prices move with the slippage). Method: three full lab runs per row: full costs, half costs (2.5 + 2.5 bps), zero costs (gross, before fees and slippage; funding is included in all three). Costs in R = gross total R minus net total R of the same row.

| row | trades | gross total R (0 bps) | net total R (5+5) | costs total R | costs per trade R | net total R at half costs (2.5+2.5) | avg R full / half / gross | trades half vs full |
|---|---|---|---|---|---|---|---|---|
| F0 | 666 | +105.3 | +91.6 | 13.8 | 0.021 | +97.9 | +0.137 / +0.147 / +0.157 | 668 vs 666 |
| F1 | 26902 | -48.7 | -718.2 | 669.5 | 0.025 | -384.8 | -0.027 / -0.014 / -0.002 | 26898 vs 26902 |
| M5d | 22749 | +33.8 | -529.2 | 563.0 | 0.025 | -249.4 | -0.023 / -0.011 / +0.001 | 22754 vs 22749 |
| M5dn | 22819 | +34.7 | -530.1 | 564.9 | 0.025 | -249.4 | -0.023 / -0.011 / +0.002 | 22824 vs 22819 |
| M5h4 | 23770 | +111.4 | -1446.7 | 1558.1 | 0.066 | -675.8 | -0.061 / -0.028 / +0.005 | 23779 vs 23770 |
| M5h4n | 23873 | +117.6 | -1447.2 | 1564.8 | 0.066 | -673.0 | -0.061 / -0.028 / +0.005 | 23882 vs 23873 |
| M5h1 | 24897 | +273.2 | -3154.1 | 3427.3 | 0.138 | -1480.4 | -0.127 / -0.059 / +0.011 | 24903 vs 24897 |
| M5h1n | 25042 | +277.4 | -3166.2 | 3443.6 | 0.138 | -1484.5 | -0.126 / -0.059 / +0.011 | 25048 vs 25042 |
| M15d | 8220 | -38.4 | -239.6 | 201.2 | 0.024 | -139.1 | -0.029 / -0.017 / -0.005 | 8240 vs 8220 |
| M15dn | 8222 | -39.2 | -240.5 | 201.3 | 0.024 | -140.0 | -0.029 / -0.017 / -0.005 | 8242 vs 8222 |
| M15h4 | 8792 | +101.6 | -464.5 | 566.1 | 0.064 | -183.6 | -0.053 / -0.021 / +0.012 | 8798 vs 8792 |
| M15h4n | 8796 | +100.3 | -466.1 | 566.3 | 0.064 | -185.0 | -0.053 / -0.021 / +0.011 | 8802 vs 8796 |
| M15h1 | 7971 | +129.0 | -931.7 | 1060.7 | 0.133 | -413.4 | -0.117 / -0.052 / +0.016 | 7973 vs 7971 |
| M15h1n | 7974 | +128.8 | -932.3 | 1061.0 | 0.133 | -413.7 | -0.117 / -0.052 / +0.016 | 7976 vs 7974 |
| P5d | 5531 | -54.9 | -531.8 | 476.9 | 0.086 | -308.2 | -0.096 / -0.056 / -0.010 | 5535 vs 5531 |
| P5h4 | 15343 | +476.2 | -1958.0 | 2434.1 | 0.159 | -796.6 | -0.128 / -0.052 / +0.031 | 15345 vs 15343 |
| P5h1 | 30986 | +108.2 | -8234.4 | 8342.6 | 0.269 | -4265.4 | -0.266 / -0.138 / +0.003 | 30995 vs 30986 |
| P15d | 3702 | -51.4 | -360.6 | 309.2 | 0.084 | -216.5 | -0.097 / -0.058 / -0.014 | 3701 vs 3702 |
| P15h4 | 8992 | +183.9 | -1149.8 | 1333.7 | 0.148 | -515.7 | -0.128 / -0.057 / +0.020 | 9006 vs 8992 |
| P15h1 | 15767 | -2.5 | -4290.0 | 4287.5 | 0.272 | -2258.3 | -0.272 / -0.143 / -0.000 | 15774 vs 15767 |

## T3. Account (start 54, goal 1000, ruin below 12, three slots, capm 9.5, month-block bootstrap, 2000 paths, pool all months 2021-01..2026-11)

Cell = P(goal) % / P(ruin) %, median end equity, after 1, 3 and 12 months. "Median trades in the first month" = trades a three-slot book takes in a calendar month starting empty (median over the 71 months of the pool), the bootstrap itself draws whole months.


**net costs (5+5 bps), f=0.30**

| row | 1 month | 3 months | 12 months | median trades taken in a month |
|---|---|---|---|---|
| F0 | 0.0 / 2, 49 | 2.1 / 17, 53 | 27.3 / 47, 22 | 6 |
| F1 | 0.0 / 92, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 290 |
| M5d | 0.0 / 85, 10 | 0.1 / 100, 9 | 0.1 / 100, 9 | 218 |
| M5dn | 0.0 / 86, 10 | 0.1 / 100, 10 | 0.1 / 100, 10 | 218 |
| M5h4 | 0.0 / 100, 9 | 0.0 / 100, 9 | 0.0 / 100, 9 | 235 |
| M5h4n | 0.0 / 100, 9 | 0.0 / 100, 9 | 0.0 / 100, 9 | 236 |
| M5h1 | 0.0 / 100, 11 | 0.0 / 100, 11 | 0.0 / 100, 11 | 260 |
| M5h1n | 0.0 / 100, 11 | 0.0 / 100, 11 | 0.0 / 100, 11 | 262 |
| M15d | 0.0 / 69, 9 | 0.0 / 98, 9 | 0.0 / 100, 8 | 80 |
| M15dn | 0.0 / 69, 9 | 0.0 / 98, 9 | 0.0 / 100, 8 | 80 |
| M15h4 | 1.5 / 97, 9 | 1.6 / 98, 9 | 1.6 / 98, 9 | 87 |
| M15h4n | 1.5 / 97, 9 | 1.6 / 98, 9 | 1.6 / 98, 9 | 87 |
| M15h1 | 0.0 / 92, 11 | 0.1 / 100, 11 | 0.1 / 100, 11 | 89 |
| M15h1n | 0.0 / 92, 11 | 0.1 / 100, 11 | 0.1 / 100, 11 | 89 |
| P5d | 0.0 / 54, 12 | 0.0 / 92, 11 | 0.1 / 100, 11 | 59 |
| P5h4 | 0.0 / 92, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 146 |
| P5h1 | 0.0 / 100, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 315 |
| P15d | 0.0 / 45, 14 | 0.1 / 88, 11 | 0.1 / 100, 11 | 40 |
| P15h4 | 0.0 / 85, 12 | 1.5 / 98, 11 | 1.6 / 98, 11 | 92 |
| P15h1 | 0.0 / 98, 11 | 0.0 / 100, 11 | 0.0 / 100, 11 | 178 |

**net costs (5+5 bps), f=0.10**

| row | 1 month | 3 months | 12 months | median trades taken in a month |
|---|---|---|---|---|
| F0 | 0.0 / 0, 54 | 0.0 / 0, 63 | 4.2 / 2, 123 | 6 |
| F1 | 0.0 / 7, 26 | 0.0 / 94, 12 | 0.0 / 100, 12 | 290 |
| M5d | 0.0 / 7, 27 | 0.0 / 76, 12 | 0.0 / 100, 12 | 218 |
| M5dn | 0.0 / 7, 27 | 0.0 / 76, 12 | 0.0 / 100, 12 | 218 |
| M5h4 | 0.0 / 73, 12 | 0.0 / 100, 11 | 0.0 / 100, 11 | 235 |
| M5h4n | 0.0 / 73, 12 | 0.0 / 100, 11 | 0.0 / 100, 11 | 236 |
| M5h1 | 0.0 / 97, 11 | 0.0 / 100, 11 | 0.0 / 100, 11 | 260 |
| M5h1n | 0.0 / 97, 11 | 0.0 / 100, 11 | 0.0 / 100, 11 | 262 |
| M15d | 0.0 / 4, 41 | 0.0 / 35, 19 | 0.0 / 98, 12 | 80 |
| M15dn | 0.0 / 4, 41 | 0.0 / 35, 19 | 0.0 / 98, 12 | 80 |
| M15h4 | 0.0 / 32, 20 | 0.1 / 91, 11 | 0.1 / 100, 11 | 87 |
| M15h4n | 0.0 / 32, 20 | 0.1 / 91, 11 | 0.1 / 100, 11 | 87 |
| M15h1 | 0.0 / 68, 12 | 0.0 / 99, 11 | 0.0 / 100, 11 | 89 |
| M15h1n | 0.0 / 68, 12 | 0.0 / 99, 11 | 0.0 / 100, 11 | 89 |
| P5d | 0.0 / 18, 33 | 0.0 / 63, 12 | 0.0 / 99, 12 | 59 |
| P5h4 | 0.0 / 62, 12 | 0.1 / 96, 12 | 0.2 / 100, 12 | 146 |
| P5h1 | 0.0 / 100, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 315 |
| P15d | 0.0 / 10, 38 | 0.0 / 46, 14 | 0.1 / 97, 12 | 40 |
| P15h4 | 0.0 / 49, 12 | 0.2 / 89, 12 | 0.5 / 99, 12 | 92 |
| P15h1 | 0.0 / 97, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 178 |

**half costs (2.5+2.5 bps), f=0.30**

| row | 1 month | 3 months | 12 months | median trades taken in a month |
|---|---|---|---|---|
| F0 | 0.0 / 2, 49 | 2.5 / 16, 56 | 29.4 / 45, 35 | 6 |
| F1 | 0.0 / 59, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 290 |
| M5d | 0.0 / 75, 11 | 0.2 / 98, 10 | 0.2 / 100, 10 | 218 |
| M5dn | 1.5 / 74, 11 | 1.8 / 97, 10 | 1.8 / 98, 10 | 218 |
| M5h4 | 1.5 / 96, 9 | 1.5 / 98, 9 | 1.5 / 98, 9 | 235 |
| M5h4n | 1.5 / 96, 9 | 1.5 / 98, 9 | 1.5 / 98, 9 | 236 |
| M5h1 | 0.0 / 99, 11 | 0.0 / 100, 11 | 0.0 / 100, 11 | 260 |
| M5h1n | 0.0 / 99, 11 | 0.0 / 100, 11 | 0.0 / 100, 11 | 262 |
| M15d | 0.0 / 64, 11 | 0.5 / 96, 9 | 0.7 / 99, 8 | 80 |
| M15dn | 0.0 / 64, 11 | 0.5 / 96, 9 | 0.7 / 99, 8 | 80 |
| M15h4 | 1.5 / 96, 9 | 1.8 / 98, 9 | 1.8 / 98, 9 | 87 |
| M15h4n | 1.5 / 96, 9 | 1.8 / 98, 9 | 1.8 / 98, 9 | 87 |
| M15h1 | 1.4 / 82, 11 | 1.7 / 98, 11 | 1.7 / 98, 11 | 89 |
| M15h1n | 1.4 / 82, 11 | 1.7 / 98, 11 | 1.7 / 98, 11 | 89 |
| P5d | 0.0 / 45, 15 | 0.0 / 88, 11 | 0.2 / 100, 11 | 60 |
| P5h4 | 0.0 / 86, 12 | 0.5 / 99, 12 | 0.6 / 99, 12 | 146 |
| P5h1 | 0.0 / 100, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 315 |
| P15d | 0.0 / 39, 19 | 0.1 / 83, 11 | 0.3 / 100, 11 | 40 |
| P15h4 | 0.0 / 74, 12 | 2.9 / 96, 11 | 3.2 / 97, 11 | 92 |
| P15h1 | 0.0 / 98, 12 | 0.1 / 100, 12 | 0.1 / 100, 12 | 178 |

**half costs (2.5+2.5 bps), f=0.10**

| row | 1 month | 3 months | 12 months | median trades taken in a month |
|---|---|---|---|---|
| F0 | 0.0 / 0, 54 | 0.0 / 0, 64 | 5.0 / 1, 131 | 6 |
| F1 | 0.0 / 0, 36 | 0.0 / 46, 13 | 0.0 / 100, 12 | 290 |
| M5d | 0.0 / 3, 39 | 0.0 / 36, 18 | 0.0 / 99, 12 | 218 |
| M5dn | 0.0 / 3, 39 | 0.0 / 37, 18 | 0.0 / 99, 12 | 218 |
| M5h4 | 0.0 / 46, 15 | 0.0 / 96, 11 | 0.0 / 100, 11 | 235 |
| M5h4n | 0.0 / 46, 15 | 0.0 / 95, 12 | 0.0 / 100, 12 | 236 |
| M5h1 | 0.0 / 92, 11 | 0.0 / 100, 11 | 0.0 / 100, 11 | 260 |
| M5h1n | 0.0 / 92, 11 | 0.0 / 100, 11 | 0.0 / 100, 11 | 262 |
| M15d | 0.0 / 3, 45 | 0.0 / 24, 27 | 0.0 / 89, 12 | 80 |
| M15dn | 0.0 / 3, 45 | 0.0 / 24, 27 | 0.0 / 89, 12 | 80 |
| M15h4 | 0.0 / 15, 28 | 0.1 / 77, 12 | 0.1 / 100, 11 | 87 |
| M15h4n | 0.0 / 14, 28 | 0.1 / 77, 12 | 0.1 / 100, 11 | 87 |
| M15h1 | 0.0 / 47, 14 | 0.0 / 93, 11 | 0.1 / 100, 11 | 89 |
| M15h1n | 0.0 / 47, 14 | 0.0 / 93, 11 | 0.1 / 100, 11 | 89 |
| P5d | 0.0 / 13, 36 | 0.0 / 51, 12 | 0.4 / 96, 12 | 60 |
| P5h4 | 0.0 / 43, 15 | 1.1 / 86, 12 | 2.0 / 98, 12 | 146 |
| P5h1 | 0.0 / 98, 12 | 0.0 / 100, 12 | 0.0 / 100, 12 | 315 |
| P15d | 0.0 / 7, 40 | 0.0 / 36, 20 | 0.2 / 92, 12 | 40 |
| P15h4 | 0.0 / 30, 23 | 1.5 / 76, 12 | 2.6 / 97, 12 | 92 |
| P15h1 | 0.0 / 79, 12 | 0.1 / 99, 12 | 0.1 / 100, 12 | 178 |
