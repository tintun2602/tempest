# Breadth: the 4h breakout on every USDC-margined perpetual (branch `lab-trades`, 2026-12-14)

## Summary (numbers from the scripts; no recommendation beyond the tables)

1. **The edge is not there on coins it was never tuned on.** UNEW (33 of the 34 other tradable USDC coins had trades; history from the USDT twin): avg R -0.011 per trade at 5+5 bps, 95 % month-block interval [-0.057, +0.037], PF 0.94, 2,173 trades; at 5+15 bps -0.028 [-0.073, +0.018]. U7 on the same windows and rules: +0.137, PF 1.68.
2. **Survivorship check (UOLD: 133 USDT perpetuals with history before 2022-01, 18 delisted, 129 with trades):** -0.027 [-0.063, +0.010] at 5+5, PF 0.85; -0.045 [-0.080, -0.008] at 5+15. Only 31 % of UOLD coins have a positive total R, the median coin -0.025 R a trade; negative in all three periods, long side -0.075 and short +0.005.
3. **Not only old coins:** by months of history UNEW goes +0.181 (under 24 months, 6 coins, 121 trades), -0.012 (24-47), +0.019 (48-71), -0.032 (72+); the correlation of a coin's avg R with its history is -0.49 for UNEW and -0.20 for UOLD, so the edge is not concentrated in old coins (the small young group is a handful of trades).
4. **Trades a month by breadth:** U7 9.1 (7.5 taken with 3 slots); UALL (U7 + UNEW, 40 coins) 38.9 signals, 19.0 taken with 3 slots, 25.3 with 5, 30.9 with 8, 35.0 with 12; UOLD 147.7. Clustering: 54 % of days have no entry, 16 % have 3 or more, 3 % have 8 or more, max 24 in a day.
5. **UALL avg R +0.024 (PF 1.13, +68 R) at 5+5 and +0.011 at 5+15, all of it from U7:** the 33 other coins add -23 R at 5+5 and -61 R at 5+15.
6. **Account (12 m, P(goal)/P(ruin)):** U7 3 x 0.30 27/47 and 3 x 0.20 22/21 (reference, matches the earlier cells). UALL 3 x 0.30 4/93, 3 x 0.20 3/74, 5 x 0.20 6/89, 5 x 0.12 4/60, 8 x 0.12 7/68, 8 x 0.08 4/40, 12 x 0.08 5/47, 12 x 0.05 1/15 (5+5 for all coins); at 5+15 for the non-U7 coins every cell is lower. **No combination improves on U7 3 x 0.30 in both P(goal) and P(ruin)**; the combinations with the lowest ruin (12 x 0.05, 8 x 0.08) have a goal chance of 1-4 %.
7. **Margin and order size:** with the per-slot cap 0.95 x 30 / slots the total notional with all slots full is a median 5.5-10.5x and p95 7.3-15.4x the account, never near the 30x limit, in every combination. At 54 USDT the notional at the median stop (11.4 %) is 23.8 USDT for 12 x 0.05 (32 % of trades under 20 USDT), 38 USDT for 8 x 0.08 and 12 x 0.08 (5 % under 20), above 57 USDT elsewhere; no trade falls under 5 USDT.
8. **Caveats:** history comes from the USDT twin (liquidity and costs differ from the USDC books, thin coins likely cost more than 5+15 bps); today's USDC list is itself a survivor list (UOLD is the correction and is worse); fills are at 4h bar prices with stops managed per 4h bar (live polls every minute); simultaneous signals are cut by slot order, a fixed random order of the coins; the other coins have few trades each; the bootstrap treats months as independent; wider-stop coins (median stop 11.4 % in UALL against 9 % in U7) get smaller positions at the same risk.

---

## 0. Universe

USDC-margined perpetuals with 4h files in the public archive: 42. Delisted (last 4h month before 2026-11): MATICUSDC (last 2024-09). No USDC symbol lacks a USDT twin (checked: all 42 twins have 4h files; MATICUSDC's twin MATICUSDT is the old MATIC contract).

| symbol (USDC) | USDC first month | USDT twin first month | twin last month |
|---|---|---|---|
| 1000BONKUSDC | 2024-05 | 2023-11 | 2026-11 |
| 1000PEPEUSDC | 2024-03 | 2023-05 | 2026-11 |
| 1000SHIBUSDC | 2024-03 | 2021-05 | 2026-11 |
| AAVEUSDC | 2025-06 | 2020-10 | 2026-11 |
| ADAUSDC | 2025-03 | 2020-01 | 2026-11 |
| ARBUSDC | 2024-04 | 2023-03 | 2026-11 |
| AVAXUSDC | 2024-03 | 2020-09 | 2026-11 |
| BCHUSDC | 2024-04 | 2020-01 | 2026-11 |
| BIOUSDC | 2025-08 | 2025-01 | 2026-11 |
| BNBUSDC | 2024-01 | 2020-02 | 2026-11 |
| BOMEUSDC | 2024-04 | 2024-03 | 2026-11 |
| BTCUSDC | 2024-01 | 2020-01 | 2026-11 |
| CRVUSDC | 2024-07 | 2020-09 | 2026-11 |
| DATAIPUSDC | 2026-07 | 2026-07 | 2026-11 |
| DOGEUSDC | 2024-01 | 2020-07 | 2026-11 |
| ENAUSDC | 2024-05 | 2024-04 | 2026-11 |
| ETHFIUSDC | 2024-05 | 2024-03 | 2026-11 |
| ETHUSDC | 2024-01 | 2020-01 | 2026-11 |
| FILUSDC | 2024-04 | 2020-10 | 2026-11 |
| HBARUSDC | 2025-03 | 2021-03 | 2026-11 |
| HYPEUSDC | 2026-11 | 2025-05 | 2026-11 |
| IPUSDC | 2025-03 | 2025-02 | 2026-11 |
| KAITOUSDC | 2025-03 | 2025-02 | 2026-11 |
| LINKUSDC | 2024-02 | 2020-01 | 2026-11 |
| LTCUSDC | 2024-04 | 2020-01 | 2026-11 |
| MATICUSDC | 2024-04 | 2020-10 | 2024-09 |
| NEARUSDC | 2024-04 | 2020-10 | 2026-11 |
| NEOUSDC | 2024-04 | 2020-02 | 2026-11 |
| ORDIUSDC | 2024-02 | 2023-11 | 2026-11 |
| PENGUUSDC | 2025-07 | 2024-12 | 2026-11 |
| PNUTUSDC | 2025-03 | 2024-11 | 2026-11 |
| SOLUSDC | 2024-01 | 2020-09 | 2026-11 |
| SUIUSDC | 2024-02 | 2023-05 | 2026-11 |
| TIAUSDC | 2024-04 | 2023-10 | 2026-11 |
| TRUMPUSDC | 2025-03 | 2025-01 | 2026-11 |
| TRXUSDC | 2026-11 | 2020-01 | 2026-11 |
| UNIUSDC | 2025-06 | 2020-09 | 2026-11 |
| WIFUSDC | 2024-04 | 2024-01 | 2026-11 |
| WLDUSDC | 2024-03 | 2023-07 | 2026-11 |
| WLFIUSDC | 2025-09 | 2025-08 | 2026-11 |
| XRPUSDC | 2024-01 | 2020-01 | 2026-11 |
| ZECUSDC | 2025-11 | 2020-02 | 2026-11 |

* **U7** (7): BTCUSDT, ETHUSDT, BNBUSDT, XRPUSDT, SOLUSDT, DOGEUSDT, ADAUSDT
* **UNEW** (34, tradable USDC coins other than U7, history from the USDT twin): 1000BONKUSDT, 1000PEPEUSDT, 1000SHIBUSDT, AAVEUSDT, ARBUSDT, AVAXUSDT, BCHUSDT, BIOUSDT, BOMEUSDT, CRVUSDT, DATAIPUSDT, ENAUSDT, ETHFIUSDT, FILUSDT, HBARUSDT, HYPEUSDT, IPUSDT, KAITOUSDT, LINKUSDT, LTCUSDT, NEARUSDT, NEOUSDT, ORDIUSDT, PENGUUSDT, PNUTUSDT, SUIUSDT, TIAUSDT, TRUMPUSDT, TRXUSDT, UNIUSDT, WIFUSDT, WLDUSDT, WLFIUSDT, ZECUSDT
* **UOLD** (133, every USDT perpetual with 4h history starting before 2022-01, U7 excluded, 18 of them delisted: AKROUSDT, AUDIOUSDT, BTCSTUSDT, BTSUSDT, BTTUSDT, BZRXUSDT, DODOUSDT, DOTECOUSDT, EOSUSDT, HNTUSDT, KEEPUSDT, LENDUSDT, LUNAUSDT, MATICUSDT, SRMUSDT, SXPUSDT, TOMOUSDT, YFIIUSDT); overlap with UNEW: 14 coins
* **UALL** = U7 + UNEW (41)

## T1. Per set and cost level (4h / 1d / 96, live rules, RISK 1 %, LEVERAGE 2, five windows)

Cost levels: 5+5 = 5 bps fee + 5 bps slippage per fill; 5+15 = 5 bps fee + 15 bps slippage (non-U7 coins only). Signals per month = trades / 73.0 months (a coin counts only while it has history).

| set / cost | coins | trades | signals per month | win % | avg R | median R | PF | total R | R / yr | worst | 2020-12..22 | 2023-24 | 2025-26 | long | short |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| U7 5+5 | 7 | 666 | 9.1 | 66.1 | +0.137 | +0.04 | 1.68 | +91.6 | +15.0 | -1.1 | +0.117 | +0.113 | +0.191 | +0.162 | +0.104 |
| UNEW 5+5 | 33 | 2173 | 29.8 | 64.0 | -0.011 | +0.03 | 0.94 | -23.3 | -3.8 | -1.2 | -0.030 | -0.035 | +0.013 | -0.056 | +0.024 |
| UNEW 5+15 | 33 | 2169 | 29.7 | 62.2 | -0.028 | +0.02 | 0.85 | -61.2 | -10.1 | -1.2 | -0.042 | -0.059 | -0.003 | -0.074 | +0.007 |
| UOLD 5+5 | 129 | 10784 | 147.7 | 63.5 | -0.027 | +0.03 | 0.85 | -290.2 | -47.7 | -8.0 | -0.019 | -0.025 | -0.037 | -0.075 | +0.005 |
| UOLD 5+15 | 129 | 10784 | 147.7 | 61.6 | -0.045 | +0.02 | 0.76 | -486.9 | -80.0 | -7.9 | -0.034 | -0.048 | -0.054 | -0.095 | -0.012 |
| UALL 5+5 | 40 | 2839 | 38.9 | 64.5 | +0.024 | +0.03 | 1.13 | +68.2 | +11.2 | -1.2 | +0.019 | +0.003 | +0.041 | +0.007 | +0.039 |
| UALL 5+15 | 40 | 2835 | 38.8 | 63.1 | +0.011 | +0.02 | 1.06 | +30.4 | +5.0 | -1.2 | +0.012 | -0.014 | +0.028 | -0.005 | +0.025 |

### Month-block 95 % interval of avg R

| set / cost | avg R | 95 % |
|---|---|---|
| UNEW 5+5 | -0.011 | [-0.057, +0.037] |
| UNEW 5+15 | -0.028 | [-0.073, +0.018] |
| UOLD 5+5 | -0.027 | [-0.063, +0.010] |
| UOLD 5+15 | -0.045 | [-0.080, -0.008] |

### Distribution over coins (5+5)

**UNEW**: 33 coins with at least 5 trades; share with positive total R 55 %; median coin avg R +0.009; mean of coin avg R +0.022.
Best five by total R (chosen after the fact, descriptive only): FILUSDT +12.8 R (72 trades), IPUSDT +6.4 R (18 trades), HYPEUSDT +5.5 R (21 trades), TRUMPUSDT +4.6 R (20 trades), BIOUSDT +2.6 R (29 trades). Worst five: CRVUSDT -13.0 R (127), UNIUSDT -9.7 R (98), ZECUSDT -9.0 R (125), LTCUSDT -8.7 R (97), NEARUSDT -6.1 R (123).

Avg R by months of history inside the windows (2020-12..2026-11, max 72):

| months of history | coins | trades | pooled avg R | median coin avg R |
|---|---|---|---|---|
| <24 | 6 | 121 | +0.181 | +0.167 |
| 24-47 | 13 | 598 | -0.012 | +0.005 |
| 48-71 | 2 | 170 | +0.019 | +0.020 |
| 72+ | 12 | 1284 | -0.032 | -0.035 |

Correlation of coin avg R with months of history: -0.49

**UOLD**: 127 coins with at least 5 trades; share with positive total R 31 %; median coin avg R -0.025; mean of coin avg R -0.018.
Best five by total R (chosen after the fact, descriptive only): FILUSDT +12.8 R (72 trades), KLAYUSDT +12.8 R (35 trades), SANDUSDT +12.5 R (82 trades), COTIUSDT +8.4 R (95 trades), SXPUSDT +7.1 R (82 trades). Worst five: BATUSDT -16.8 R (128), IOTAUSDT -13.9 R (125), BALUSDT -13.5 R (77), DENTUSDT -13.3 R (84), DEFIUSDT -13.2 R (106).

Avg R by months of history inside the windows (2020-12..2026-11, max 72):

| months of history | coins | trades | pooled avg R | median coin avg R |
|---|---|---|---|---|
| 48-71 | 54 | 3796 | -0.014 | -0.014 |
| 72+ | 73 | 6982 | -0.034 | -0.035 |

Correlation of coin avg R with months of history: -0.20

## T2. Clustering (UALL, 5+5)

Entries per calendar day across UALL: mean 1.30, share of days with none 54 %, median 0, p90 4, p99 13, max 24. Days with 3 or more entries: 16 %, with 8 or more: 3.2 %.

| slots | signals taken | share of all signals | taken per month |
|---|---|---|---|
| 3 | 1387 | 49 % | 19.0 |
| 5 | 1844 | 65 % | 25.3 |
| 8 | 2254 | 79 % | 30.9 |
| 12 | 2552 | 90 % | 35.0 |

## T3. Account (start 54, goal 1000, ruin below 12, month-block bootstrap, 2000 paths, pool 2021-01..2026-11)

Per-slot margin cap = 0.95 x 30 / slots (the live rule: each position gets at most 1/slots of the margin), so the sum of notionals cannot pass 28.5x by construction. "Median / p95 total notional" = all slots full, trades drawn at random from the set's trade list, notional of each = min(f / stop distance, cap); the "uncapped" figures use f / stop distance without the cap and are flagged when above 28.5x (about the 30x the venue allows at this leverage). Ties between simultaneous signals are broken by a fixed random order of the coins (U7 reference rows: the earlier fixed order). Cell = P(goal) % / P(ruin) %, median end equity.

| set | cost | slots | f | 12 m | 24 m | trades taken per month (median / mean) | total notional x acct: median / p95 (capped) | uncapped median / p95 | exceeds 28.5x uncapped |
|---|---|---|---|---|---|---|---|---|---|
| U7 (reference) | 5+5 | 3 | 0.30 | 27 / 47, 22 | 37 / 57, 12 | 6 / 7.7 | 10.5 / 15.3 | 10.5 / 15.4 | no |
| U7 (reference) | 5+5 | 3 | 0.20 | 22 / 21, 123 | 46 / 30, 255 | 6 / 7.7 | 7.0 / 10.2 | 7.0 / 10.2 | no |
| UALL | 5+5 | 3 | 0.30 | 4 / 93, 11 | 4 / 95, 11 | 18 / 19.4 | 8.3 / 13.5 | 8.3 / 13.6 | no |
| UALL | 5+5 | 3 | 0.20 | 3 / 74, 11 | 5 / 90, 11 | 18 / 19.4 | 5.5 / 9.1 | 5.5 / 9.1 | no |
| UALL | 5+5 | 5 | 0.20 | 6 / 89, 11 | 6 / 93, 11 | 25 / 25.8 | 9.4 / 13.3 | 9.4 / 13.9 | no |
| UALL | 5+5 | 5 | 0.12 | 4 / 60, 12 | 8 / 80, 12 | 25 / 25.8 | 5.6 / 8.3 | 5.6 / 8.3 | no |
| UALL | 5+5 | 8 | 0.12 | 7 / 68, 12 | 10 / 83, 12 | 29 / 31.5 | 9.1 / 12.1 | 9.1 / 12.4 | no |
| UALL | 5+5 | 8 | 0.08 | 4 / 40, 27 | 10 / 60, 12 | 29 / 31.5 | 6.1 / 8.3 | 6.1 / 8.3 | no |
| UALL | 5+5 | 12 | 0.08 | 5 / 47, 17 | 10 / 68, 12 | 33 / 35.6 | 9.2 / 11.5 | 9.2 / 11.8 | no |
| UALL | 5+5 | 12 | 0.05 | 1 / 15, 47 | 6 / 35, 39 | 33 / 35.6 | 5.7 / 7.4 | 5.7 / 7.4 | no |
| UALL | 5+15 non-U7 | 3 | 0.30 | 3 / 95, 10 | 3 / 97, 10 | 18 / 19.3 | 8.3 / 13.4 | 8.3 / 13.5 | no |
| UALL | 5+15 non-U7 | 3 | 0.20 | 2 / 82, 11 | 3 / 94, 11 | 18 / 19.3 | 5.5 / 9.0 | 5.5 / 9.0 | no |
| UALL | 5+15 non-U7 | 5 | 0.20 | 4 / 92, 11 | 4 / 96, 11 | 25 / 25.7 | 9.3 / 13.2 | 9.3 / 13.7 | no |
| UALL | 5+15 non-U7 | 5 | 0.12 | 2 / 68, 12 | 5 / 86, 12 | 25 / 25.7 | 5.6 / 8.2 | 5.6 / 8.2 | no |
| UALL | 5+15 non-U7 | 8 | 0.12 | 5 / 76, 12 | 7 / 88, 12 | 29 / 31.4 | 9.1 / 12.0 | 9.1 / 12.3 | no |
| UALL | 5+15 non-U7 | 8 | 0.08 | 2 / 47, 16 | 6 / 70, 12 | 29 / 31.4 | 6.0 / 8.2 | 6.0 / 8.2 | no |
| UALL | 5+15 non-U7 | 12 | 0.08 | 2 / 55, 12 | 6 / 76, 12 | 33 / 35.5 | 9.1 / 11.4 | 9.1 / 11.7 | no |
| UALL | 5+15 non-U7 | 12 | 0.05 | 0 / 21, 37 | 3 / 46, 20 | 33 / 35.5 | 5.7 / 7.3 | 5.7 / 7.3 | no |

### Minimum order size (account 54 USDT; notional = min(f / stop distance, cap) x 54)

| slots | f | median stop % (UALL) | notional at the median stop, USDT | share of UALL trades under 5 USDT | under 20 USDT | median notional over trades |
|---|---|---|---|---|---|---|
| 3 | 0.30 | 11.4 | 142.6 | 0.0 % | 0.0 % | 142.6 |
| 3 | 0.20 | 11.4 | 95.1 | 0.0 % | 0.0 % | 95.1 |
| 5 | 0.20 | 11.4 | 95.1 | 0.0 % | 0.0 % | 95.1 |
| 5 | 0.12 | 11.4 | 57.0 | 0.0 % | 0.6 % | 57.0 |
| 8 | 0.12 | 11.4 | 57.0 | 0.0 % | 0.6 % | 57.0 |
| 8 | 0.08 | 11.4 | 38.0 | 0.0 % | 5.2 % | 38.0 |
| 12 | 0.08 | 11.4 | 38.0 | 0.0 % | 5.2 % | 38.0 |
| 12 | 0.05 | 11.4 | 23.8 | 0.0 % | 32.3 % | 23.8 |

## Verification
* **U7 rows equal the earlier base:** 666 trades, +91.6 R, PF 1.68, avg +0.137 (T1), and the U7 reference account cells equal the earlier ones (27/47 and 22/21 at 12 months).
* **Symbol independence:** the lab simulates every pair separately (own feed, own open-position slot); checked: 1000SHIBUSDT run alone in the 734-day window gives the same 25 trades, all columns identical, as inside the 8-symbol batch G00. The sets were run in batches of 8 symbols (`G00`..`G19`, `U7`), at 5+5 and 5+15 (`...w`, slippage 15 bps).
* **4h bars per coin (history in the archive, cached): U7** 13,655-15,228 (median 15,046); **UNEW** 965-15,216 (median 7,653); **UOLD** 182-15,216 (median 12,869). Per window, a coin enters only after 200 daily candles of trend history.
* **Data:** the monthly 4h/1d/1h/funding files of all 160 symbols were prefetched into `SIM/cache` (39,896 files; 10,670 months before a listing do not exist and are marked with empty files, which the archive reader now treats as not published; this changes nothing for existing caches). Missing months before listing return no candles (lab log: "no futures candles in the archive" for a coin in a window it does not exist in).
* **Code added (lab only):** empty cache file = file not published (`archive.rs`). Tests: 353 passed, 0 failed, 1 ignored; clippy the same 3 warnings, none new.
* **Not verified:** costs on the thin coins (no order-book data), the live bot's behaviour with 40 coins (rate limits, 3-minute entry rule), delisting dates inside the windows beyond the archive's last month, the USDC contracts' own history (they start 2024-2025).

## Files
Report `docs/lab-2026-12-10/breadth_report.md`; scripts `b_list.py`, `b_prefetch.py`, `b_run.sh`, `b_runjobs.py`, `b_an.py`, `b_acct.py` and `simlib_b.py` (the bootstrap with up to 16 slots); data in `SIM/bout/` (symbol lists `sets.json`, `first_last.json`).
