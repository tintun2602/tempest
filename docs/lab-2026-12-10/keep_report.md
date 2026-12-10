# Keep-rule variants (4 pairs BTC/ETH/BNB/XRP USDT perps), follow-up study

Setup as before: lab-trades worktree (new commit adds `exit_price`, `peak_gain` columns to LAB_TRADES_CSV, nothing else), windows 0/730/1460 plus the two gap fillers (same gap rule), LEVERAGE=2, BREAKEVEN_ROI_PCT=5, risk 1 %, TRAILING_STOP_ATR=2, LOCK_RSI=15, LOCK_PCT=50, ENTRY_RSI_1H=25, same costs; only LAB_KEEP_PCT / LAB_KEEP_FROM differ. E (50/2.5) and B (no keep) were re-run with the new columns and reproduce the earlier 4-pair numbers (E n=426, +25.7 R; B n=346, +56.0 R). `keep_share` (lab.rs:897) has no limit that blocks any of the ten combinations (any percent > 0 and any from-threshold works; it needs the trailing stop on, which it is). All 10 requested variants were run as specified. Scripts: kan.py, krun.sh; trades: kout/*.csv, k_trades.pkl.

Definitions: variant KS_T = keep S % of the best price gain once the best gain is at least T % in price. T2 uses 4000 resamples of the 73 calendar months (same draws for every variant, so differences are paired). T4 = trades with R>0 and a positive best gain; share = (price gain at the exit fill) / (best price gain reached before the exit bar). Winner sets differ between variants (B has 110 winners, E 283), so T4 compares different populations. T3 uses the same seed and draws for all variants.

## T1 (4 pairs, breakout, entries 2020-12-27..2026-12-08)

| variant | n | win % | avg R | median R | PF | total R | max loss streak | p10 | p50 | p90 | hold d | avg R 20-22 | avg R 23-24 | avg R 25-26 | total R 20-22 | total R 23-24 | total R 25-26 | avg R long | avg R short |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| E | 426 | 66.4 | +0.060 | +0.15 | 1.28 | +25.7 | 8 | -0.99 | +0.15 | +0.61 | 1.6 | +0.035 (172) | +0.057 (129) | +0.098 (125) | +6.1 | +7.3 | +12.3 | +0.097 | +0.001 |
| B | 346 | 31.8 | +0.162 | -0.02 | 1.65 | +56.0 | 18 | -1.01 | -0.02 | +1.43 | 2.7 | +0.086 (143) | +0.102 (106) | +0.339 (97) | +12.4 | +10.8 | +32.9 | +0.151 | +0.179 |
| K50_5 | 394 | 45.9 | +0.101 | -0.02 | 1.44 | +39.9 | 9 | -1.01 | -0.02 | +0.85 | 1.9 | +0.033 (167) | +0.109 (116) | +0.196 (111) | +5.6 | +12.6 | +21.7 | +0.129 | +0.058 |
| K50_7.5 | 370 | 37.6 | +0.122 | -0.02 | 1.51 | +45.3 | 12 | -1.01 | -0.02 | +1.05 | 2.2 | +0.048 (156) | +0.120 (109) | +0.235 (105) | +7.5 | +13.0 | +24.7 | +0.144 | +0.089 |
| K50_10 | 358 | 33.2 | +0.135 | -0.02 | 1.55 | +48.2 | 22 | -1.01 | -0.02 | +1.22 | 2.5 | +0.054 (152) | +0.088 (108) | +0.311 (98) | +8.2 | +9.5 | +30.5 | +0.127 | +0.147 |
| K50_15 | 352 | 31.8 | +0.148 | -0.02 | 1.61 | +52.0 | 21 | -1.01 | -0.02 | +1.24 | 2.6 | +0.056 (148) | +0.106 (106) | +0.332 (98) | +8.3 | +11.2 | +32.6 | +0.139 | +0.161 |
| K33_2.5 | 378 | 65.1 | +0.133 | +0.11 | 1.58 | +50.2 | 8 | -1.01 | +0.11 | +1.11 | 2.1 | +0.083 (155) | +0.122 (113) | +0.214 (110) | +12.8 | +13.8 | +23.5 | +0.166 | +0.081 |
| K33_5 | 363 | 44.9 | +0.156 | -0.02 | 1.66 | +56.8 | 9 | -1.01 | -0.02 | +1.19 | 2.3 | +0.102 (151) | +0.136 (110) | +0.260 (102) | +15.4 | +15.0 | +26.5 | +0.178 | +0.123 |
| K33_10 | 349 | 33.2 | +0.153 | -0.02 | 1.62 | +53.4 | 18 | -1.01 | -0.02 | +1.31 | 2.6 | +0.082 (146) | +0.103 (106) | +0.314 (97) | +11.9 | +10.9 | +30.5 | +0.154 | +0.151 |
| K25_2.5 | 368 | 65.2 | +0.135 | +0.08 | 1.58 | +49.7 | 8 | -1.01 | +0.08 | +1.16 | 2.2 | +0.075 (151) | +0.133 (111) | +0.223 (106) | +11.3 | +14.8 | +23.6 | +0.147 | +0.116 |
| K25_5 | 359 | 45.1 | +0.149 | -0.02 | 1.63 | +53.7 | 9 | -1.01 | -0.02 | +1.22 | 2.4 | +0.096 (148) | +0.127 (109) | +0.251 (102) | +14.2 | +13.9 | +25.6 | +0.166 | +0.123 |
| K25_10 | 348 | 33.3 | +0.152 | -0.02 | 1.62 | +52.8 | 18 | -1.01 | -0.02 | +1.31 | 2.7 | +0.080 (145) | +0.102 (106) | +0.313 (97) | +11.6 | +10.8 | +30.4 | +0.151 | +0.152 |

## T2 month-block bootstrap (4000 resamples of 73 calendar months), 95% CI of difference

| variant | avg R minus E | total R minus E | avg R minus B | total R minus B | point: total R diff vs E / vs B | point avg diff vs E / vs B |
|---|---|---|---|---|---|---|
| E | - | - | [-0.196, -0.021] | [-59.1, -5.4] | +0.0 / -30.3 | +0.000 / -0.102 |
| B | [+0.021, +0.196] | [+5.4, +59.1] | - | - | +30.3 / +0.0 | +0.102 / +0.000 |
| K50_5 | [+0.002, +0.087] | [-0.0, +30.3] | [-0.132, +0.001] | [-38.5, +3.6] | +14.2 / -16.1 | +0.041 / -0.061 |
| K50_7.5 | [+0.010, +0.123] | [+2.0, +40.7] | [-0.097, +0.011] | [-29.5, +5.8] | +19.6 / -10.8 | +0.062 / -0.040 |
| K50_10 | [+0.010, +0.152] | [+1.4, +46.8] | [-0.066, +0.004] | [-20.0, +2.2] | +22.5 / -7.8 | +0.074 / -0.027 |
| K50_15 | [+0.015, +0.173] | [+2.8, +52.8] | [-0.041, +0.004] | [-11.7, +1.6] | +26.4 / -4.0 | +0.088 / -0.014 |
| K33_2.5 | [+0.014, +0.140] | [+3.8, +48.1] | [-0.076, +0.012] | [-20.1, +6.9] | +24.5 / -5.8 | +0.073 / -0.029 |
| K33_5 | [+0.028, +0.173] | [+8.4, +57.0] | [-0.046, +0.026] | [-11.8, +10.9] | +31.1 / +0.8 | +0.096 / -0.005 |
| K33_10 | [+0.020, +0.179] | [+4.7, +54.3] | [-0.029, +0.006] | [-9.0, +2.1] | +27.7 / -2.6 | +0.093 / -0.009 |
| K25_2.5 | [+0.013, +0.148] | [+3.1, +48.2] | [-0.069, +0.010] | [-19.9, +5.6] | +24.1 / -6.3 | +0.075 / -0.027 |
| K25_5 | [+0.019, +0.167] | [+4.6, +54.0] | [-0.050, +0.017] | [-14.9, +7.3] | +28.0 / -2.4 | +0.089 / -0.012 |
| K25_10 | [+0.017, +0.177] | [+4.1, +53.4] | [-0.032, +0.005] | [-10.1, +1.9] | +27.1 / -3.3 | +0.091 / -0.010 |

### Trade overlap (share of the variant's trades that also exist in B / E with identical symbol, side, entry time)

| variant | n | in B | in E | exit-time identical to B |
|---|---|---|---|---|
| E | 426 | 80 % | 100 % | 44 % |
| B | 346 | 100 % | 99 % | 100 % |
| K50_5 | 394 | 88 % | 99 % | 63 % |
| K50_7.5 | 370 | 94 % | 99 % | 78 % |
| K50_10 | 358 | 97 % | 99 % | 89 % |
| K50_15 | 352 | 98 % | 99 % | 95 % |
| K33_2.5 | 378 | 90 % | 100 % | 62 % |
| K33_5 | 363 | 95 % | 99 % | 80 % |
| K33_10 | 349 | 99 % | 99 % | 96 % |
| K25_2.5 | 368 | 93 % | 100 % | 68 % |
| K25_5 | 359 | 96 % | 99 % | 83 % |
| K25_10 | 348 | 99 % | 99 % | 97 % |

## T4 winners only (R>0 and peak gain>0): exit price gain / best price gain before the exit bar

| variant | winners | median share | mean share | mean share capped at 1 | share of winners with share>1 | median best gain % | median exit gain % |
|---|---|---|---|---|---|---|---|
| E | 283 | 0.49 | 0.45 | 0.45 | 0 % | 4.6 | 2.2 |
| B | 110 | 0.46 | 0.41 | 0.41 | 0 % | 14.8 | 5.7 |
| K50_5 | 181 | 0.49 | 0.46 | 0.46 | 0 % | 7.9 | 3.8 |
| K50_7.5 | 139 | 0.49 | 0.46 | 0.46 | 0 % | 9.8 | 4.8 |
| K50_10 | 119 | 0.50 | 0.43 | 0.43 | 0 % | 12.4 | 6.0 |
| K50_15 | 112 | 0.50 | 0.42 | 0.42 | 0 % | 14.8 | 7.4 |
| K33_2.5 | 246 | 0.32 | 0.36 | 0.36 | 0 % | 5.4 | 1.7 |
| K33_5 | 163 | 0.32 | 0.39 | 0.39 | 0 % | 8.7 | 3.0 |
| K33_10 | 116 | 0.42 | 0.41 | 0.41 | 0 % | 14.3 | 5.6 |
| K25_2.5 | 240 | 0.24 | 0.31 | 0.31 | 0 % | 5.7 | 1.3 |
| K25_5 | 162 | 0.25 | 0.35 | 0.35 | 0 % | 9.1 | 2.5 |
| K25_10 | 116 | 0.42 | 0.40 | 0.40 | 0 % | 14.7 | 5.4 |

## T3 sizing (start 65, goal 1000, ruin <12, max_open 2, 4 pairs; same draws for all variants). Cell: P(goal)/P(ruin) in %, median final equity (run without goal stop)


**pool all 2021-01..2026-11, 24 months**

| variant | f=10% | f=15% | f=20% | f=25% | f=30% |
|---|---|---|---|---|---|
| E | 1/2 88 | 5/14 78 | 9/31 52 | 12/49 15 | 13/63 11 |
| B | 5/1 153 | 15/8 161 | 22/20 132 | 25/35 77 | 25/49 13 |
| K50_5 | 2/1 114 | 8/9 110 | 14/23 85 | 18/40 43 | 19/56 12 |
| K50_7.5 | 2/1 125 | 11/8 125 | 17/22 98 | 21/39 50 | 21/54 12 |
| K50_10 | 4/1 137 | 14/9 142 | 21/22 115 | 24/38 64 | 24/51 12 |
| K50_15 | 5/0 152 | 15/8 161 | 22/20 131 | 25/35 78 | 25/50 12 |
| K33_2.5 | 5/0 149 | 16/8 158 | 23/22 130 | 25/37 70 | 26/52 12 |
| K33_5 | 6/0 175 | 18/6 200 | 26/16 186 | 29/30 119 | 29/44 37 |
| K33_10 | 5/1 153 | 16/8 161 | 23/20 133 | 26/35 81 | 25/49 14 |
| K25_2.5 | 6/1 152 | 17/8 160 | 23/21 135 | 26/37 74 | 27/50 12 |
| K25_5 | 6/0 161 | 17/7 175 | 23/19 151 | 26/34 90 | 27/48 23 |
| K25_10 | 5/1 152 | 15/8 158 | 22/20 132 | 25/36 76 | 25/50 12 |

**pool 2023-01..2026-11, 24 months**

| variant | f=10% | f=15% | f=20% | f=25% | f=30% |
|---|---|---|---|---|---|
| E | 1/1 95 | 5/10 88 | 10/24 66 | 13/43 31 | 15/58 12 |
| B | 7/0 189 | 20/4 217 | 28/14 200 | 32/26 134 | 32/40 53 |
| K50_5 | 5/0 164 | 17/4 185 | 25/14 165 | 28/26 122 | 29/40 58 |
| K50_7.5 | 5/0 160 | 17/5 172 | 23/16 148 | 26/30 92 | 26/43 34 |
| K50_10 | 6/0 166 | 17/6 180 | 24/16 158 | 28/29 102 | 28/43 36 |
| K50_15 | 7/0 186 | 20/5 216 | 28/14 195 | 32/27 129 | 32/41 48 |
| K33_2.5 | 6/1 158 | 16/7 170 | 24/20 136 | 28/34 78 | 29/49 12 |
| K33_5 | 9/0 208 | 24/4 257 | 32/13 245 | 36/25 181 | 36/37 85 |
| K33_10 | 7/0 190 | 20/4 220 | 28/13 202 | 32/26 138 | 32/40 53 |
| K25_2.5 | 7/0 181 | 19/6 203 | 27/17 175 | 31/29 109 | 31/44 36 |
| K25_5 | 8/0 193 | 22/5 225 | 30/15 213 | 33/27 143 | 34/40 60 |
| K25_10 | 7/0 189 | 20/4 217 | 28/14 200 | 32/26 134 | 32/40 53 |

**Rolling starts (first of each month, windows fitting before 2026-12-01; 24m: 48 starts, 12m: 60), max_open 2**

| variant | 24m f=15 | 24m f=20 | 24m f=25 | 12m f=15 | 12m f=20 | 12m f=25 |
|---|---|---|---|---|---|---|
| E | 0/12 62 | 0/38 32 | 2/67 11 | 0/8 62 | 0/15 53 | 2/32 37 |
| B | 0/2 104 | 2/21 77 | 2/38 37 | 0/0 88 | 0/13 67 | 2/23 44 |
| K50_5 | 0/12 95 | 0/27 65 | 0/46 19 | 0/10 75 | 0/15 61 | 2/27 51 |
| K50_7.5 | 0/4 109 | 0/23 88 | 0/35 44 | 0/3 75 | 0/13 70 | 0/20 55 |
| K50_10 | 0/8 79 | 2/27 50 | 2/54 12 | 0/7 70 | 0/17 57 | 2/23 44 |
| K50_15 | 0/2 104 | 2/23 77 | 2/38 41 | 0/0 79 | 0/13 59 | 2/23 43 |
| K33_2.5 | 0/2 121 | 0/27 88 | 2/44 38 | 0/0 84 | 0/13 68 | 2/25 49 |
| K33_5 | 0/2 165 | 0/15 137 | 2/35 87 | 0/0 99 | 0/12 80 | 2/22 64 |
| K33_10 | 0/4 107 | 2/21 78 | 2/38 40 | 0/3 88 | 0/13 67 | 2/23 44 |
| K25_2.5 | 0/2 129 | 0/19 104 | 0/35 54 | 0/0 93 | 0/13 75 | 0/22 55 |
| K25_5 | 0/2 137 | 0/19 119 | 2/38 61 | 0/0 92 | 0/13 75 | 2/22 54 |
| K25_10 | 0/6 104 | 2/21 78 | 2/38 38 | 0/5 88 | 0/13 67 | 2/23 44 |

## T5 summary sorted by total R

| variant | total R | avg R | PF | win % | P(goal)/P(ruin) f=20, 24m all months | same, 2023+ pool | realised share of best gain (median / mean) |
|---|---|---|---|---|---|---|---|
| K33_5 | +56.8 | +0.156 | 1.66 | 44.9 | 26/16 | 32/13 | 0.32 / 0.39 |
| B | +56.0 | +0.162 | 1.65 | 31.8 | 22/20 | 28/14 | 0.46 / 0.41 |
| K25_5 | +53.7 | +0.149 | 1.63 | 45.1 | 23/19 | 30/15 | 0.25 / 0.35 |
| K33_10 | +53.4 | +0.153 | 1.62 | 33.2 | 23/20 | 28/13 | 0.42 / 0.41 |
| K25_10 | +52.8 | +0.152 | 1.62 | 33.3 | 22/20 | 28/14 | 0.42 / 0.40 |
| K50_15 | +52.0 | +0.148 | 1.61 | 31.8 | 22/20 | 28/14 | 0.50 / 0.42 |
| K33_2.5 | +50.2 | +0.133 | 1.58 | 65.1 | 23/22 | 24/20 | 0.32 / 0.36 |
| K25_2.5 | +49.7 | +0.135 | 1.58 | 65.2 | 23/21 | 27/17 | 0.24 / 0.31 |
| K50_10 | +48.2 | +0.135 | 1.55 | 33.2 | 21/22 | 24/16 | 0.50 / 0.43 |
| K50_7.5 | +45.3 | +0.122 | 1.51 | 37.6 | 17/22 | 23/16 | 0.49 / 0.46 |
| K50_5 | +39.9 | +0.101 | 1.44 | 45.9 | 14/23 | 25/14 | 0.49 / 0.46 |
| E | +25.7 | +0.060 | 1.28 | 66.4 | 9/31 | 10/24 | 0.49 / 0.45 |

## Reading (no recommendation)

**Monotone pattern?** Partly.
* At keep share 50: yes, monotone in the threshold. Total R 39.9 / 45.3 / 48.2 / 52.0 for from 5 / 7.5 / 10 / 15 % (E at 2.5 %: 25.7, B: 56.0). Win % falls 45.9 -> 37.6 -> 33.2 -> 31.8 and the exits become more like B's (identical exit time to B in 63 / 78 / 89 / 95 % of trades).
* At smaller share: not monotone. At every threshold, moving from 50 to 33 % raises total R sharply (2.5: 25.7 -> 50.2; 5: 39.9 -> 56.8; 10: 48.2 -> 53.4), but 33 -> 25 does nothing (49.7 / 53.7 / 52.8). Along the threshold at 33 and 25 the best value is at 5 %, not at the latest threshold (K33_5 +56.8 vs K33_10 +53.4; K25_5 +53.7 vs K25_10 +52.8), within noise of each other. So "later threshold or smaller share -> closer to B" holds for share 50 and for 50 -> 33, not beyond.
* A different feature: with from = 2.5 % any share gives about 65 % winners and a max loss streak of 8 (E, K33_2.5, K25_2.5), because the stop is above the entry early; with from >= 10 % the win rate returns to B's 32-33 %. K33_2.5 / K25_2.5 sit at +50 R, between E and B.

**Statistically indistinguishable from B (CI of the difference in avg R and in total R both include 0):** all ten variants. The closest calls: K50_5 (avg R minus B [-0.132, +0.001], total R [-38.5, +3.6]) and K50_7.5 ([-0.097, +0.011], [-29.5, +5.8]) are leaning below B but still include 0. K33_5 is the highest in total R (+0.8 above B) with CI [-11.8, +10.9]: no evidence it beats B.

**Distinguishable from E (both CIs exclude 0):** K50_7.5, K50_10, K50_15, K33_2.5, K33_5, K33_10, K25_2.5, K25_5, K25_10. K50_5 is borderline (avg R [+0.002, +0.087], total R [-0.0, +30.3]). So in this sample every milder keep rule except possibly K50_5 is better than the live E, and none is separable from B.

**Profit given back (T4):** among winners, E realises a median 0.49 (mean 0.45) of its best gain, B 0.46 (0.41), K50 variants 0.49-0.50 (mean 0.42-0.46), K33 0.32-0.42, K25 0.24-0.42 (median). The median follows the keep share by construction (where keep applies); the means are all within 0.31-0.46. The population differs a lot: E's winners reach a median best gain of 4.6 %, B's 14.8 %. K33_5 and K25_5 secure 0.32 / 0.25 median share while keeping B's total R; B's own trail already returns about 0.41-0.46 of the best gain.

**By period:** B's advantage is concentrated in 2025-26 (+32.9 R of its +56.0; avg R +0.339). In 2020-22 and 2023-24 K33_5 is ahead of B (+0.102 vs +0.086; +0.136 vs +0.102) and in 2025-26 behind (+0.260 vs +0.339). That is one regime carrying the total.

**How sure can we be?**
* Sample: 346-426 trades per variant, avg-R sampling interval of one variant about +/-0.1 R; differences between variants are paired and much tighter (+/-0.03 to +/-0.1) because 88-99 % of trades share symbol, side and entry time with B (the variants differ only in how some trades exit), so the comparisons rest on the few dozen trades whose exits differ, not on 350 independent ones.
* Multiple comparisons: 10 variants x 2 reference points x 2 metrics = 40 unadjusted 95 % intervals; about 2 would exclude the truth by chance. The grid was also chosen after B beat E on the same data, and the top-ranked variant (K33_5) is the maximum of ten correlated candidates, so its lead is biased upward. Do not treat the T5 ordering among B, K33_5, K25_5, K33_10, K25_10, K50_15 (all within +/-4 R, 53-57) as a ranking.
* Sizing (T3): sampling error is about +/-1 point (2000 paths, shared draws); differences of 1-4 points between the near-B variants are inside the uncertainty of the underlying avg R. The bootstrap P(goal) amplifies small R differences (K33_5 26 % vs B 22 % at f=20, all months; 32 % vs 28 % in 2023+) and both pools rank the variants in the same order, but the rolling-start results (48 overlapping starts) show 0-2 % goal for all variants and cannot rank them (ruin at f=20 24m: K33_5 15 %, B 21 %, E 38 %; one start is 2 points).
* One lab, one period, 4 pairs, same costs; the live rule differences from the first report (bar extremes vs 5-minute marks, ATR fixed at entry) apply to keep as well. Not run: other pairs, other trail multiples, combined changes to the trail.


# Addendum: share sweep at threshold 2.5 %

## Share sweep at threshold 2.5 % (4 pairs)

| keep share | n | win % | avg R | PF | total R | max loss streak | exits differing from B | total R 20-22 | 23-24 | 25-26 | P(goal)/P(ruin) f=20 24m all | 2023+ |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 (B) | 346 | 31.8 | +0.162 | 1.65 | +56.0 | 18 | 0 % | +12.4 | +10.8 | +32.9 | 22/20 | 28/14 |
| 10 (K10_2.5) | 351 | 60.7 | +0.166 | 1.71 | +58.4 | 9 | 12 % | +13.2 | +13.1 | +32.1 | 24/20 | 32/13 |
| 15 (K15_2.5) | 354 | 63.6 | +0.161 | 1.69 | +56.9 | 9 | 20 % | +13.1 | +13.4 | +30.3 | 26/18 | 33/12 |
| 20 (K20_2.5) | 362 | 64.6 | +0.159 | 1.68 | +57.6 | 8 | 27 % | +14.2 | +13.9 | +29.4 | 26/20 | 32/14 |
| 25 (K25_2.5) | 368 | 65.2 | +0.135 | 1.58 | +49.7 | 8 | 32 % | +11.3 | +14.8 | +23.6 | 23/21 | 27/17 |
| 33 (K33_2.5) | 378 | 65.1 | +0.133 | 1.58 | +50.2 | 8 | 38 % | +12.8 | +13.8 | +23.5 | 23/22 | 24/20 |
| 40 (K40_2.5) | 393 | 65.4 | +0.113 | 1.49 | +44.3 | 8 | 46 % | +10.2 | +13.5 | +20.7 | 22/23 | 22/19 |
| 45 (K45_2.5) | 407 | 65.8 | +0.088 | 1.39 | +35.9 | 8 | 51 % | +9.4 | +9.7 | +16.7 | 17/25 | 18/19 |
| 50 (E) | 426 | 66.4 | +0.060 | 1.28 | +25.7 | 8 | 56 % | +6.1 | +7.3 | +12.3 | 9/31 | 10/24 |

### 95 % month-block interval of total R difference (4000 resamples)

| share | minus B | minus E | point vs B / vs E |
|---|---|---|---|
| 10 | [-3.1, +6.7] | [+7.6, +60.7] | +2.4 / +32.7 |
| 15 | [-8.3, +8.4] | [+8.5, +56.9] | +0.9 / +31.2 |
| 20 | [-7.7, +9.9] | [+9.1, +58.3] | +1.6 / +31.9 |
| 40 | [-30.0, +4.4] | [+2.8, +36.3] | -11.7 / +18.6 |
| 45 | [-43.1, +0.1] | [-1.0, +24.3] | -20.2 / +10.2 |

### Trades choked early (proxy; first-reach time of 2.5 % is not in the CSV)

Proxy A: reason=stop, best gain >= 2.5 %, hold <= 8 h (exit within 2 bars of entry). Proxy B: stop exits with best gain >= 2.5 % whose price gain is within 0.3 pp of share x best gain, i.e. exited at the keep level (this also includes trades that ran for days first; the time of first reaching 2.5 % is not in the CSV, so the exact 'same or next bar' count would need a lab change and was not made).

| share | proxy A | proxy B: keep-level exits | of which winners (R>0) |
|---|---|---|---|
| 10 | 34 | 144 | 130 |
| 15 | 39 | 156 | 151 |
| 20 | 41 | 161 | 160 |
| 25 | 47 | 170 | 170 |
| 33 | 58 | 180 | 180 |
| 40 | 66 | 190 | 190 |
| 45 | 71 | 198 | 198 |
| 50 | 83 | 210 | 210 |
| 0 (B) | 30 | - | - |

## Reading

Total R is NOT a single cliff and not smooth either. Shares 0-20 form a plateau (56.0, 58.4, 56.9, 57.6; differences to B within [-8, +10] R, all intervals include 0). Between 20 and 25 there is a step down of 7.9 R (57.6 -> 49.7; 2025-26 period 29.4 -> 23.6), 25 and 33 are flat (49.7, 50.2), and from 33 up it falls steadily and a bit faster: 44.3 (40), 35.9 (45), 25.7 (50), i.e. about -6, -8, -10 R per step. The nearest thing to a cliff is therefore between 20 and 25 (small, +-noise) and a continuing decline beyond 33; the 45 -> 50 step is the largest. Avg R and PF behave the same way (plateau ~0.16 / 1.7 to share 20, then 0.135 -> 0.113 -> 0.088 -> 0.060). Win % is about 61-66 % for every share from 10 up (any keep at 2.5 % flips the win rate from 32 % to 60 %+), max loss streak 8-9 versus B's 18, and the share of exits that differ from B rises roughly linearly (12 % at 10 to 56 % at 50). Sizing ranks the same: P(goal)/P(ruin) at f=20 is 24/20, 26/18, 26/20 for shares 10-20 (all months; B 22/20), then 23/21, 23/22, 22/23, 17/25, 9/31 (2023+ pool: 32/13, 33/12, 32/14, 27/17, 24/20, 22/19, 18/19, 10/24).

Statistics: for shares 10, 15, 20 the interval of total R minus B includes 0 and minus E excludes it; 40 is borderline vs B ([-30.0, +4.4]) and clearly above E ([+2.8, +36.3]); 45 is borderline vs B ([-43.1, +0.1]) and not separable from E ([-1.0, +24.3]). With ~350-430 trades per variant, 88-99 % of the same entries, and 9 variants now tried at this threshold on top of the earlier 10, the location of the step between 20 and 25 is not established; what the data supports is "shares up to about 20 are not distinguishable from no keep, shares from about 40 up lose R, between is unclear".
