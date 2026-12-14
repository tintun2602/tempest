# Round two: structural premia and breadth, hours to days (USDC-perp universe)

## Summary

1. RESULT: nothing passes TEST. Three of 536 DEV configurations qualified on DEV and were frozen: A and B (residual 7-day momentum, long top-1 / short bottom-1 or top-2 / bottom-2 of the 41-coin universe, rebalanced every 8 h) and C (long the two most negative-funding coins when the funding spread pays, 24 h). TEST needs net > 0 with daily t >= 2 and positive at 1.5x costs.
2. TEST: A +17.8 bps/day (t 1.16), B +12.5 (t 1.13), C -2.1 (t -0.27). A and B stay positive (also at 1.5x costs: +10.0 and +5.3) but with t about 1.2 they miss the t >= 2 bar; C is flat to negative. DEV had +48 / +29 / +27 bps/day at t 3.4 / 3.3 / 3.1.
3. The best of the lot is the 7-day momentum idea (A): DEV +48 bps/day, TEST +18 bps/day, the same sign and about 37 % of the DEV size. The price part is significant on TEST (price t 2.24) and costs (-15.6 bps/day) eat about half of it. It is directionally supported but not established.
4. Trades per day: A rebalances 3 times a day (turnover 1.6x gross per day, 2 legs), B 3 times a day with 4 legs, C 1 time a day but is invested only 8 % of days. Rebalances that keep a coin do not trade.
5. Account view for A (2 positions, fits N = 3 and 6): TEST mean 5.4 %/month at 1x gross and 16.3 % at 3x, but the worst TEST month is -49 % at 1x and -147 % at 3x (worst day -16 %, worst week -36 %): 3x gross is not survivable. B (4 legs, N = 6): 3.8 %/month at 1x, worst -35 %.
6. A is lumpy: TEST per year (bps/day) 2024-H2 4, 2025 4, 2026 40. Almost all of the TEST profit is in 2026; two of the three TEST periods are about zero. DEV was also dominated by 2021 (+109 bps/day; 2022 +9).
7. Funding: the funding part of A and B is about -1 bps/day (noise); the carry families F1 (carry cross-section, 144 configs) and F2 (funding extremes, 60 configs) have no robust edge: F1's one qualifier is a long-only buy of the most negative funding coins, a price bet (price t 3.2, funding +0.7 bps/day) that failed on TEST (price -6.8 bps/day, funding +6.0). Funding premia exist (C collected +6 bps/day on TEST) but price moves swamp them.
8. Reversal does not work: 150 of the 153 reversal configurations in F3 and F4 have a negative mean (best +1.2 bps/day, t 0.16). Momentum is positive in 119 of 153 configurations, strongest at a 7-day look-back (best t 3.4 in F4, 3.0 in F3), weaker at 14 days (best t about 2.1), 30 days (1.7) and 3 days (1.3 to 2.0); at 4 h to 24 h it is weak.
9. Robustness of the DEV signal (DEV only): rebalance phase shifts (1 to 7 h) keep A positive but lower (t 2.3 to 3.3); DOGE is the largest single contributor to A (14.5 of 62.8 bps/day price pnl); costs x1.5 leave A at t 2.9. On an alternative universe without survivorship from the USDC list (the 7 pairs + 30 highest-2021-volume USDT perps) A drops to t 2.1, B to t 2.9, C to t 2.0 and the years 2022 and 2024 turn negative: the effect leans on 2021 and on the chosen coins.
10. Survivorship warning: the universe is by construction coins that still trade (USDC listing alive in 2026-11) with history from the USDT twin; coins that died are absent. This can flatter any strategy that holds long positions in coins that later got USDC listings (C, and the long leg of A). The effect on market-neutral momentum is of unknown sign; the alternative-universe check in item 9 is only a partial answer.
11. Verified: leak check on the portfolio weights (200 random timestamps per family at the open of a bar, with the bar's own close, return and funding removed): 0 mismatches for F1, F2 (abs and z), F3, F4, F5a, F5b; two deliberately leaky controls are caught (19 and 64 of 200). Funding is charged at each timestamp while held. Costs are on turnover.
12. Not verified: live minimum order sizes and symbol filters for the USDC contracts at 54 USDC; actual USDC-contract funding and spreads (history is the USDT twin); slippage of 3 and 6 bps is an assumption for coins with thin books; no intra-hour stops or liquidation modelled; rebalance fills at the hourly open.
13. Recommendation: no qualified rule. If the owner wants to keep one idea for a paper-trading test, it is A (3 rebalances a day, 2 positions) at <= 1x gross, accepting that the worst month in 2.5 years of TEST was about -49 % at 1x; no basis for 3x. A pre-registered forward test of 3 to 6 months would be needed to separate it from zero.

## Universe (never chosen by performance)

Built from the public archive listing (`data/futures/um/monthly/klines/` prefixes ending in `USDC`): 42 USDC perpetuals exist; MATICUSDC is excluded because its files stop in 2024-09; 41 remain (all with files up to 2026-11). History is taken from the USDT twin at 1h (monthly klines and monthly `fundingRate` files); a coin enters the tests from the first day of the first full calendar month of twin data (coins that already traded before 2020-12 enter on 2020-12-01 and are scored only after their look-back is filled). Missing: IPUSDT funding after 2026-06 (charged as zero), nothing else was missing. Because the first full month of twin data is used, USDC history is not used at all.

| coin | twin data from | enters tests | USDC data from |
|---|---|---|---|
| 1000BONK | 2023-11 | 2023-12-01 | 2024-05 |
| 1000PEPE | 2023-05 | 2023-06-01 | 2024-03 |
| 1000SHIB | 2021-05 | 2021-06-01 | 2024-03 |
| AAVE | 2020-10 | 2020-12-01 | 2025-06 |
| ADA | 2020-01 | 2020-12-01 | 2025-03 |
| ARB | 2023-03 | 2023-04-01 | 2024-04 |
| AVAX | 2020-09 | 2020-12-01 | 2024-03 |
| BCH | 2020-01 | 2020-12-01 | 2024-04 |
| BIO | 2025-01 | 2025-02-01 | 2025-08 |
| BNB | 2020-02 | 2020-12-01 | 2024-01 |
| BOME | 2024-03 | 2024-04-01 | 2024-04 |
| BTC | 2020-01 | 2020-12-01 | 2024-01 |
| CRV | 2020-09 | 2020-12-01 | 2024-07 |
| DATAIP | 2026-07 | 2026-08-01 | 2026-07 |
| DOGE | 2020-07 | 2020-12-01 | 2024-01 |
| ENA | 2024-04 | 2024-05-01 | 2024-05 |
| ETHFI | 2024-03 | 2024-04-01 | 2024-05 |
| ETH | 2020-01 | 2020-12-01 | 2024-01 |
| FIL | 2020-10 | 2020-12-01 | 2024-04 |
| HBAR | 2021-03 | 2021-04-01 | 2025-03 |
| HYPE | 2025-05 | 2025-06-01 | 2026-11 |
| IP | 2025-02 | 2025-03-01 | 2025-03 |
| KAITO | 2025-02 | 2025-03-01 | 2025-03 |
| LINK | 2020-01 | 2020-12-01 | 2024-02 |
| LTC | 2020-01 | 2020-12-01 | 2024-04 |
| NEAR | 2020-10 | 2020-12-01 | 2024-04 |
| NEO | 2020-02 | 2020-12-01 | 2024-04 |
| ORDI | 2023-11 | 2023-12-01 | 2024-02 |
| PENGU | 2024-12 | 2025-01-01 | 2025-07 |
| PNUT | 2024-11 | 2024-12-01 | 2025-03 |
| SOL | 2020-09 | 2020-12-01 | 2024-01 |
| SUI | 2023-05 | 2023-06-01 | 2024-02 |
| TIA | 2023-10 | 2023-11-01 | 2024-04 |
| TRUMP | 2025-01 | 2025-02-01 | 2025-03 |
| TRX | 2020-01 | 2020-12-01 | 2026-11 |
| UNI | 2020-09 | 2020-12-01 | 2025-06 |
| WIF | 2024-01 | 2024-02-01 | 2024-04 |
| WLD | 2023-07 | 2023-08-01 | 2024-03 |
| WLFI | 2025-08 | 2025-09-01 | 2025-09 |
| XRP | 2020-01 | 2020-12-01 | 2024-01 |
| ZEC | 2020-02 | 2020-12-01 | 2025-11 |

Eligible coins: 19 in 2021-03, 21 in 2022-03 and 2023-03, 29 in 2024-03 (rising to 41 by 2026).

## Method
- Panel of hourly bars. A decision for the bar that opens at T uses only closes up to the bar before it (the last closed bar is skipped in momentum scores), funding events with timestamp strictly before T and rolling statistics shifted by one bar. Trade at the open of the bar; hold to the next rebalance (open to open).
- Portfolio per unit of gross notional (gross = 1 when invested). Costs per side: fee 4 bps (5 bps variant) + slippage 1 bp BTC and ETH, 3 bps BNB, XRP, SOL, DOGE, ADA, 6 bps others, charged on turnover (a coin that stays in the book does not trade). Stress x1.5.
- Funding: at each funding timestamp F the portfolio pays w x rate x notional if it holds the coin during the hour that starts at F (long pays positive funding, receives negative; shorts the reverse). Positions closed at F are not charged; positions opened at F are. Funding events of 4-hour coins are all charged.
- Statistics per day: net return series (price + funding - costs), t of the mean over all calendar days, per year, worst day and week, drawdown of the cumulative daily sum. Account view: the daily return per unit of gross is multiplied by the leverage (1x or 3x gross relative to the account) and summed per calendar month (no compounding, no margin or liquidation model).
- DEV 2021-01-01 to 2024-06-30 (the TEST panel was built only once, in `test_once.py`, after `finalists.json` was written; the script refuses to run twice).
- Qualification (DEV): mean > 0, daily t >= 3, every DEV year positive, all parameter neighbours (one step in k, L, hold, thresholds) positive, and for price families net positive with funding set to zero, for funding families (F1, F2) price t >= -2.
- Code: `bp.py` (panel, scores, weights, evaluation), `fams.py` (grids), `run_dev.py`, `select.py`, `leak_bp.py`, `rob.py`, `rob2.py`, `test_once.py`, `mkreport2.py`.

## Configurations tried

| family | configurations |
|---|---|
| F1 funding carry cross-section | 144 |
| F2 funding extremes | 60 |
| F3 momentum / reversal | 216 |
| F4 residual momentum / reversal | 90 |
| F5a carry + momentum | 18 |
| F5b low-vol | 8 |
| **total** | **536** |

No grid was widened after seeing results. TEST was run once for 3 frozen finalists (9 cost/period variants of the same three rules).

## DEV tables (top 5 by daily t; all numbers in bps/day of gross notional unless stated)

### Family 1: funding carry, cross-section

Grid: score = last settled funding (avg 0) or its mean over 1/3/7 days, events strictly before the trade time; k in {1,2,3}; rebalance and hold 8h or 24h; legs: long+short / long only / short only; with or without a spread threshold (spread of the two legs' funding x hold/8 must exceed 32 bps x 8/hold ... i.e. 0.0032 x 8/hold per 8h, about the round-trip cost). 144 configs.

144 configurations; mean>0: 85; t>=3: 1; best t 3.08; best mean 40.9 bps/day; median of means 1.4.

| params | mean bps/day | daily t | price bps | funding bps | cost bps | funding-zero t | years all >0 | turnover/day | %/month 1x | worst month 1x |
|---|---|---|---|---|---|---|---|---|---|---|
| avg=0, k=2, hold=24, mode=long, thr=True | 27.2 | 3.08 | 27.7 | 0.7 | -1.2 | 3.09 | yes | 0.14 | 8.3 | -10 % |
| avg=7, k=2, hold=24, mode=long, thr=True | 20.7 | 2.95 | 20.0 | 0.8 | -0.2 | 2.95 | no | 0.02 | 6.3 | 0 % |
| avg=7, k=2, hold=24, mode=ls, thr=True | 8.2 | 2.82 | 7.2 | 1.2 | -0.2 | 2.51 | no | 0.02 | 2.5 | 0 % |
| avg=0, k=3, hold=24, mode=long, thr=True | 18.9 | 2.82 | 19.6 | 0.1 | -0.8 | 2.87 | no | 0.09 | 5.8 | -4 % |
| avg=7, k=1, hold=24, mode=long, thr=True | 30.0 | 2.77 | 27.7 | 2.5 | -0.2 | 2.67 | yes | 0.03 | 9.1 | -5 % |


### Family 2: funding extremes, time series

Grid: coin bought if its last settled funding < -x (shorted if > +x), x in {3,5,10} bps per 8h, or z of the funding against its trailing 90 days below -z / above +z, z in {1.5,2.5}; hold H in {8,24,72,168}h; both sides / long only / short only; each position 1/6 of the account (up to the number of simultaneous signals, no cap: reported as max book). 60 configs.

60 configurations; mean>0: 18; t>=3: 0; best t 1.73; best mean 19.4 bps/day; median of means -14.8.

| params | mean bps/day | daily t | price bps | funding bps | cost bps | funding-zero t | years all >0 | turnover/day | %/month 1x | worst month 1x |
|---|---|---|---|---|---|---|---|---|---|---|
| sig=abs, x=5, hold=24, side=long | 14.5 | 1.73 | 14.2 | 1.7 | -1.3 | 1.54 | yes | 0.15 | 4.4 | -5 % |
| sig=abs, x=3, hold=24, side=long | 17.3 | 1.69 | 17.7 | 2.3 | -2.7 | 1.48 | yes | 0.29 | 5.3 | -12 % |
| sig=abs, x=5, hold=72, side=long | 15.5 | 1.51 | 14.8 | 1.8 | -1.1 | 1.34 | yes | 0.12 | 4.7 | -32 % |
| sig=abs, x=3, hold=72, side=long | 18.1 | 1.42 | 17.7 | 2.4 | -2.0 | 1.24 | yes | 0.21 | 5.5 | -32 % |
| sig=abs, x=5, hold=168, side=long | 18.5 | 1.37 | 17.7 | 1.7 | -0.9 | 1.24 | no | 0.09 | 5.6 | -17 % |


### Family 3: cross-sectional momentum / reversal

Grid: return over L in {4,24,72,168,336,720}h skipping the last closed bar; long top-k / short bottom-k (momentum) or the reverse (reversal); k in {1,2,3}; hold {4,24,168}h; equal weight or 1/(7-day vol). 216 configs.

216 configurations; mean>0: 82; t>=3: 0; best t 3.00; best mean 37.6 bps/day; median of means -7.4.

| params | mean bps/day | daily t | price bps | funding bps | cost bps | funding-zero t | years all >0 | turnover/day | %/month 1x | worst month 1x |
|---|---|---|---|---|---|---|---|---|---|---|
| L=168, hold=4, k=3, mode=mom, wt=eq | 21.8 | 3.00 | 38.3 | -0.3 | -16.2 | 3.04 | no | 1.79 | 6.6 | -24 % |
| L=168, hold=24, k=2, mode=mom, wt=eq | 25.4 | 2.86 | 32.6 | -0.3 | -6.9 | 2.91 | yes | 0.75 | 7.7 | -16 % |
| L=168, hold=24, k=2, mode=mom, wt=vol | 23.0 | 2.73 | 30.9 | -0.3 | -7.6 | 2.77 | yes | 0.83 | 7.0 | -16 % |
| L=168, hold=4, k=3, mode=mom, wt=vol | 17.9 | 2.67 | 37.1 | -0.2 | -19.0 | 2.70 | no | 2.11 | 5.4 | -22 % |
| L=168, hold=4, k=1, mode=mom, wt=vol | 37.6 | 2.61 | 60.0 | -0.7 | -21.8 | 2.67 | no | 2.35 | 11.4 | -34 % |


### Family 4: residual (beta-adjusted) momentum / reversal

Grid: as F3 but the return net of beta x BTC return (beta from the past 720 hourly returns); L in {24,72,168,336,720}, hold {8,24,168}, k in {1,2,3}, momentum / reversal, equal weight. 90 configs.

90 configurations; mean>0: 40; t>=3: 4; best t 3.40; best mean 48.1 bps/day; median of means -2.2.

| params | mean bps/day | daily t | price bps | funding bps | cost bps | funding-zero t | years all >0 | turnover/day | %/month 1x | worst month 1x |
|---|---|---|---|---|---|---|---|---|---|---|
| L=168, hold=8, k=1, mode=mom | 48.1 | 3.40 | 62.8 | -0.5 | -14.2 | 3.45 | yes | 1.54 | 14.6 | -27 % |
| L=168, hold=8, k=2, mode=mom | 29.2 | 3.29 | 42.0 | -0.3 | -12.5 | 3.33 | yes | 1.37 | 8.9 | -24 % |
| L=168, hold=8, k=3, mode=mom | 22.8 | 3.19 | 34.4 | -0.2 | -11.3 | 3.22 | no | 1.25 | 6.9 | -16 % |
| L=168, hold=24, k=1, mode=mom | 42.6 | 3.09 | 50.9 | -0.4 | -7.9 | 3.15 | no | 0.85 | 12.9 | -24 % |
| L=168, hold=24, k=2, mode=mom | 22.2 | 2.50 | 29.3 | -0.2 | -6.9 | 2.53 | yes | 0.75 | 6.8 | -24 % |


### Family 5a (own): carry + momentum composite

Grid: rank of -funding (3-day mean) plus rank of L-hour return (L in {72,168}); long top-k / short bottom-k; k in {1,2,3}; hold {8,24,168}. Why: the two premia (carry, momentum) are different risks, the sum should be steadier. 18 configs.

18 configurations; mean>0: 18; t>=3: 0; best t 2.53; best mean 20.7 bps/day; median of means 10.5.

| params | mean bps/day | daily t | price bps | funding bps | cost bps | funding-zero t | years all >0 | turnover/day | %/month 1x | worst month 1x |
|---|---|---|---|---|---|---|---|---|---|---|
| L=168, k=2, hold=168 | 18.9 | 2.53 | 18.9 | 2.1 | -2.1 | 2.26 | yes | 0.23 | 5.7 | -14 % |
| L=168, k=3, hold=24 | 14.0 | 2.27 | 17.6 | 2.9 | -6.5 | 1.80 | no | 0.72 | 4.3 | -16 % |
| L=168, k=3, hold=8 | 12.9 | 2.09 | 21.9 | 3.0 | -12.0 | 1.60 | no | 1.34 | 3.9 | -16 % |
| L=168, k=1, hold=168 | 20.7 | 2.04 | 20.8 | 2.2 | -2.3 | 1.84 | no | 0.25 | 6.3 | -26 % |
| L=168, k=2, hold=8 | 15.4 | 1.99 | 25.6 | 3.5 | -13.8 | 1.53 | no | 1.52 | 4.7 | -18 % |


### Family 5b (own): low-volatility long, high-volatility short

Grid: long the k lowest 7- or 30-day-volatility coins, short the k highest (k in {2,3}, hold 24 or 168h). Why: high-volatility coins are lottery-like and tend to be overpriced. 8 configs.

8 configurations; mean>0: 0; t>=3: 0; best t -1.27; best mean -9.8 bps/day; median of means -16.0.

| params | mean bps/day | daily t | price bps | funding bps | cost bps | funding-zero t | years all >0 | turnover/day | %/month 1x | worst month 1x |
|---|---|---|---|---|---|---|---|---|---|---|
| W=720, k=2, hold=168 | -9.8 | -1.27 | -10.0 | 0.7 | -0.5 | -1.36 | no | 0.05 | -3.0 | -66 % |
| W=720, k=3, hold=168 | -10.2 | -1.51 | -10.5 | 0.7 | -0.4 | -1.62 | no | 0.05 | -3.1 | -50 % |
| W=168, k=2, hold=168 | -14.2 | -1.85 | -13.5 | 0.5 | -1.2 | -1.91 | no | 0.14 | -4.3 | -44 % |
| W=720, k=2, hold=24 | -18.5 | -2.19 | -17.8 | 0.0 | -0.8 | -2.20 | no | 0.09 | -5.6 | -71 % |
| W=168, k=3, hold=168 | -15.2 | -2.26 | -14.2 | 0.1 | -1.1 | -2.28 | no | 0.13 | -4.6 | -45 % |


Qualifying configurations on DEV (all criteria above): F1 avg=0, k=2, hold=24, mode=long, thr=True; F4 L=168, hold=8, k=1, mode=mom; F4 L=168, hold=8, k=2, mode=mom. Near misses with t >= 3: F4 L=168 hold 8 k=3 (a DEV year negative), F4 L=168 hold 24 k=1 (a DEV year negative).

## Finalists: DEV vs TEST

A = F4 residual momentum L=168h, hold 8h, k=1. B = same, k=2. C = F1 funding long-only, last settled funding, k=2, hold 24h, spread threshold.

| run | mean bps/day (net) | daily t | price | funding | costs | funding-zero t | per year (bps/day) | turnover/day | worst day bps | worst week bps | max DD bps | %/month at 1x: mean / worst | %/month at 3x: mean / worst |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A DEV base | 48.1 | 3.40 | 62.8 | -0.5 | -14.2 | 3.45 | 2021: 109, 2022: 9, 2023: 45, 2024: 11 | 1.54 | -2311 | -2844 | 7445 | 14.6 / -27 | 43.9 / -81 |
| A DEV costs x1.5 | 41.0 | 2.89 | 62.8 | -0.5 | -21.4 | 2.94 | 2021: 102, 2022: 2, 2023: 38, 2024: 3 | 1.54 | -2320 | -2919 | 8427 | 12.5 / -29 | 37.4 / -88 |
| A DEV fee 5 bps | 46.6 | 3.29 | 62.8 | -0.5 | -15.8 | 3.34 | 2021: 107, 2022: 8, 2023: 44, 2024: 9 | 1.54 | -2313 | -2859 | 7646 | 14.2 / -27 | 42.5 / -82 |
| A TEST base | 17.8 | 1.16 | 34.3 | -0.9 | -15.6 | 1.22 | 2024: 4, 2025: 4, 2026: 40 | 1.60 | -1576 | -3599 | 8305 | 5.4 / -49 | 16.3 / -147 |
| A TEST costs x1.5 | 10.0 | 0.65 | 34.3 | -0.9 | -23.4 | 0.71 | 2024: -5, 2025: -3, 2026: 33 | 1.60 | -1576 | -3694 | 9379 | 3.0 / -53 | 9.1 / -158 |
| A TEST fee 5 bps | 16.2 | 1.05 | 34.3 | -0.9 | -17.2 | 1.11 | 2024: 2, 2025: 3, 2026: 39 | 1.60 | -1576 | -3619 | 8527 | 4.9 / -50 | 14.8 / -149 |
| B DEV base | 29.2 | 3.30 | 42.0 | -0.3 | -12.5 | 3.34 | 2021: 56, 2022: 4, 2023: 27, 2024: 30 | 1.37 | -1169 | -1910 | 4229 | 8.9 / -24 | 26.7 / -73 |
| B DEV costs x1.5 | 23.0 | 2.59 | 42.0 | -0.3 | -18.8 | 2.62 | 2021: 50, 2022: -3, 2023: 21, 2024: 23 | 1.37 | -1177 | -1965 | 4959 | 7.0 / -26 | 20.9 / -79 |
| B DEV fee 5 bps | 27.9 | 3.14 | 42.0 | -0.3 | -13.9 | 3.18 | 2021: 55, 2022: 2, 2023: 26, 2024: 28 | 1.37 | -1171 | -1921 | 4354 | 8.5 / -25 | 25.4 / -74 |
| B TEST base | 12.5 | 1.13 | 27.5 | -0.6 | -14.3 | 1.19 | 2024: 12, 2025: -4, 2026: 31 | 1.48 | -1032 | -2520 | 7151 | 3.8 / -35 | 11.4 / -104 |
| B TEST costs x1.5 | 5.3 | 0.48 | 27.5 | -0.6 | -21.5 | 0.54 | 2024: 5, 2025: -12, 2026: 24 | 1.48 | -1037 | -2579 | 8853 | 1.6 / -37 | 4.8 / -111 |
| B TEST fee 5 bps | 11.0 | 1.00 | 27.5 | -0.6 | -15.8 | 1.06 | 2024: 10, 2025: -6, 2026: 29 | 1.48 | -1033 | -2532 | 7504 | 3.3 / -35 | 10.0 / -106 |
| C DEV base | 27.2 | 3.08 | 27.7 | 0.7 | -1.2 | 3.09 | 2021: 82, 2022: 11, 2023: 1, 2024: 2 | 0.14 | -1774 | -2171 | 2861 | 8.3 / -10 | 24.8 / -30 |
| C DEV costs x1.5 | 26.6 | 3.02 | 27.7 | 0.7 | -1.8 | 3.02 | 2021: 81, 2022: 11, 2023: 0, 2024: 2 | 0.14 | -1779 | -2206 | 2893 | 8.1 / -10 | 24.3 / -30 |
| C DEV fee 5 bps | 27.1 | 3.07 | 27.7 | 0.7 | -1.3 | 3.07 | 2021: 82, 2022: 11, 2023: 1, 2024: 2 | 0.14 | -1775 | -2179 | 2869 | 8.2 / -10 | 24.7 / -30 |
| C TEST base | -2.1 | -0.27 | -6.8 | 6.0 | -1.2 | -1.03 | 2024: -17, 2025: 14, 2026: -11 | 0.12 | -1374 | -1852 | 6259 | -0.6 / -24 | -1.9 / -73 |
| C TEST costs x1.5 | -2.7 | -0.34 | -6.8 | 6.0 | -1.8 | -1.11 | 2024: -18, 2025: 13, 2026: -11 | 0.12 | -1374 | -1877 | 6429 | -0.8 / -25 | -2.4 / -74 |
| C TEST fee 5 bps | -2.2 | -0.28 | -6.8 | 6.0 | -1.3 | -1.05 | 2024: -17, 2025: 14, 2026: -11 | 0.12 | -1374 | -1857 | 6293 | -0.7 / -24 | -2.0 / -73 |

TEST checks against the pass rule (net > 0 with t >= 2 and positive at 1.5x costs): A: net +17.8, t 1.16, 1.5x +10.0: FAILS on t. B: +12.5, t 1.13: FAILS on t. C: -2.1, t -0.27: FAILS. Share of the result: A TEST price +34.3, funding -0.9, costs -15.6 bps/day; C TEST price -6.8, funding +6.0, costs -1.2. Positive months: A 66 %, B 55 %, C 31 %. Pooling DEV and TEST is not a test (TEST was a single look and DEV was searched).

## Leak checks

Weights from a panel containing only the open of bar t (its close, return and funding removed) compared with the weights from the full series, 30 trailing rows, 200 random timestamps in 2022 per row:

| rule | mismatches / 200 | samples with open positions |
|---|---|---|
| F1 {'avg': 0, 'k': 2, 'hold': 24, 'mode': 'long', 'thr': True} | 0 | 9 |
| F1 {'avg': 3, 'k': 2, 'hold': 8, 'mode': 'ls', 'thr': False} | 0 | 200 |
| F2 {'sig': 'abs', 'x': 5, 'hold': 24, 'side': 'both'} | 0 | 69 |
| F2 {'sig': 'z', 'x': 1.5, 'hold': 24, 'side': 'both'} | 0 | 154 |
| F3 {'L': 168, 'hold': 24, 'k': 2, 'mode': 'mom', 'wt': 'vol'} | 0 | 200 |
| F4 {'L': 168, 'hold': 8, 'k': 1, 'mode': 'mom'} | 0 | 200 |
| F5a {'L': 168, 'k': 2, 'hold': 24} | 0 | 200 |
| F5b {'W': 168, 'k': 2, 'hold': 24} | 0 | 200 |
| CONTROL leaky (own close) | 19 | 200 |
| CONTROL leaky2 (next close) | 64 | 200 |

The first configuration (C) has only 9 samples with open positions because it is rarely invested; the control that uses the bar's own close is caught in 19 of 200 samples, the control using the next close in 64 of 200 (a rank rarely changes, so not all samples differ).

## Robustness (DEV only, informational)
- Rebalance phase (A, B): shifting the decision hours by 1 to 7 h keeps A at +32 to +46 bps/day (t 2.3 to 3.3) and B at +22 to +27 (t 2.4 to 3.2).
- Cost stress on DEV: A x1.5 +41 (t 2.89), fee 5 bps +46.6 (t 3.29).
- Concentration: A's price pnl is spread over 32 coins; the top contributors are DOGE (14.5 bps/day), AVAX (8.0), 1000BONK, 1000PEPE, AAVE (about 5 each).
- Alternative universe (7 pairs + the 30 highest-quote-volume 2021 USDT perps, 37 coins, includes coins later delisted or dead such as LUNA): A +39.9 bps/day (t 2.08; years 2021 +174, 2022 -43, 2023 +9, 2024 -2), B +33.8 (t 2.85; 2021 +137, 2022 -14, 2023 +2, 2024 -14), C +28.4 (t 2.02; 2022 -19), F3 L=168 hold 24 k=2 +37.9 (t 3.35; 2024 -12). Positive but dominated by 2021.

## Rule specification (A, the only one worth keeping; NOT qualified)

Inputs: hourly klines (open, close) of the universe coins and BTC; nothing else (funding does not enter the rule). At each decision time D in {00:00, 08:00, 16:00 UTC} (the bar that opens at D is the trade bar; data up to the close of the bar that ended at D):
1. For every eligible coin i (coin has at least 168 + 2 hourly closes and 720 hourly returns history, at least 8 coins eligible): R_i = C_i[D-2h] / C_i[D-2h-168h] - 1 where C[x] is the close of the hourly bar opening at x, i.e. a 7-day return ending one hour before the last closed bar. R_BTC likewise.
2. beta_i = cov(r_i, r_BTC) / var(r_BTC) over the 720 hourly returns ending at the last closed bar's predecessor (shifted one bar), r = close-to-close hourly return.
3. score_i = R_i - beta_i * R_BTC.
4. Long the coin with the highest score and short the coin with the lowest (A), 50 % of gross each; B takes the top 2 / bottom 2, 25 % each. Positions are set to the new targets at the open of the bar at D; a coin that is already in the right side is kept (no trade); hold until the next decision time (8 h).
5. Costs and slippage assumed: 4 bps taker fee + 1 bp (BTC, ETH), 3 bps (BNB, XRP, SOL, DOGE, ADA), 6 bps (others). Funding is paid or received at 00, 08, 16 UTC.

Live needs: one data pull per 8 hours (1h klines of the ~41 USDC perpetuals, 30+ days history; BTC for beta), market orders at 00:00, 08:00, 16:00 UTC within seconds of the hour open; isolated margin; 2 positions (A) or 4 (B); at 54 USDC and 1x gross each leg is about 27 USDC (A) or 13.5 USDC (B), at 3x about 81 or 40 USDC; the exchange minimum notional (about 5 USDC is typical, but BTC/ETH contracts have higher minimums and step sizes) was NOT verified and must be checked against `exchangeInfo` filters of every candidate coin. Turnover is 1.5 to 1.6x gross a day, i.e. about 3 trades a day for A.
