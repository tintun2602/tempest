# Tempest lab trade study (real lab, `lab-trades` branch) - 65 -> 1000 USDC sizing

Everything below was MEASURED with the bot's own lab unless it says "read" (code reading) or "assumed". Code: branch `lab-trades` (commits 4f56795 trade dump + archive cache, b3d847e `LAB_NO_SIGNAL_EXIT` ablation toggle; both opt-in, simulation logic unchanged; `cargo +1.85 test --release`: 353 passed, 0 failed, 1 ignored; `cargo +1.85 clippy --all-targets`: the same 3 warnings as on the base commit dfb0c58 (2x unknown lint `manual_is_multiple_of` in meme.rs/notify.rs because 1.85 does not know it, 1x `unnecessary map on Some` in lab.rs `open_position`, pre-existing), none new). Files: SCRATCH/labsim/ (`out/*.csv` raw dumps, `lab_trades_all.pkl` merged, `t1t2.py t3.py t45.py extra.py simlib.py load.py run.sh`, tables `tables_t1t2.md tables_t345.md tables_extra.md`, `t3_boot.csv t3_roll.csv`).

## 0. What I had to do differently from the brief (important)

1. **LEVERAGE=30 gives ZERO breakout trades in the lab.** Measured: variant E, 10 pairs, window 0, risk 1 %: 0 breakout trades at LEVERAGE=30 (and at 30 with risk 2 %), 341 at 5, 345 at 3, 2 and 1 (identical 345 trades, +15.41 R at 1/2/3). Cause (read): the lab refuses an entry whose stop is at or beyond the isolated liquidation price `entry*(1 -/+ (1/leverage - 0.005))` (`src/lab.rs:675-700`, `Venue::liquidation_price` `:138-147`, `MAINT_MARGIN=0.005` `:63`). At 30x that is 2.83 % from entry, but the breakout stop is 1.5 x daily ATR: median 9.6 % of price, min 2.95 %, max 38.8 % (1164 E trades). So in the lab 30x never trades; at 5x (19.5 %) 4 of 345 trades are dropped. The live bot does not use this rule: `plan_entry` uses a lone CROSS-margin liquidation price from equity and quantity (`src/futures.rs:788-797`), which at 1-40 % risk is far away. So the lab's leverage setting is not a faithful stand-in for live 30x. **I used LEVERAGE=2 and BREAKEVEN_ROI_PCT=5** (= the same 2.5 % price move as 75 % ROI at 30x; the lab converts ROI by dividing by leverage, see audit 2). Verified that 1, 2, 3 give identical results, so neither the notional cap nor liquidation binds at LEVERAGE=2. R = ret/0.01 with RISK_PER_TRADE_PCT=1.
2. USDT perpetuals (QUOTE_ASSET=USDT) for all history; ten pairs in one run per window.
3. **Window junction gaps.** Each lab window needs ~25 days before its first entry (96 signal bars of channel + indicator warm-up: first E entries 2020-12-27 / 2022-12-28 / 2025-01-04 for windows starting 2020-12-10 / 2022-12-10 / 2024-12-10). I filled the two internal junction gaps (2022-12-10..2023-01-05 and 2024-12-10..2025-01-05) with extra runs (`LAB_DAYS=100`, `LAB_END_DAYS_AGO=1430` and `700`) and kept only their trades entered inside the gap (E 9, B 8, A 13 trades). The first 25 days of 2020-12 are not covered (no earlier window). Duplicates across windows: 0 (checked on symbol+side+entry_time for E, B and A). Trades still open at a window end (reason `end`): E 0, B 0, A 3 (all in window 0, marked to the last close 2026-12-08 23:59 UTC). One same-symbol overlap in A and one in B between a filler trade and a window trade (negligible). Data ends 2026-12-08 (run date 2026-12-10); the last month's funding is estimated by the lab (mean of the last 30 events, `extend_funding` `lab.rs:438`).
4. Variant definitions as given: E = BE(2.5 % price) + trail 2 ATR + lock 15/50 + 1h RSI gate 25 + keep 50 % from 2.5 %; B = E without keep; A = trail only (TRAILING_STOP_ATR=2). Only `breakout` rows are used (the lab simulates three strategies per symbol; each strategy has its own slot).

## 1. Fidelity audit (file:line in the `lab-trades` worktree, SCRATCH/labwt)

1. **Signal exit: yes, both sides.** Long: `breakout()` returns Sell when the close is below the lowest low of the previous 10 signal bars (`src/strategies.rs:183-193`, `BREAKOUT_EXIT_LOOKBACK=10` `:40`); short: `breakout_short()` returns `Cover` when the close is above the highest high of the previous 10 bars (`:131-135`). `simulate` acts on it at the close of every closed 4h bar (`src/lab.rs:578-596`, slippage + taker fee, reason `signal` in my CSV). It accounts for 15.8 % of E trades (avg R -0.56) and 52 % of A trades (avg R -0.15).
2. **BREAKEVEN_ROI_PCT -> price: ROI / LEVERAGE.** `StrategyParams::breakeven_reached`: `gain * leverage * 100 >= breakeven_roi_pct` (`src/strategy.rs:142-148`), i.e. price move = ROI/leverage percent (2.5 % for 75 at 30x). In the lab it is tested after the bar's exit test with the bar's best extreme (`lab.rs:511-518`): from the NEXT bar the stop is `max(stop, entry)` (long) / `min(stop, entry)` (short), where entry is the filled entry price incl. slippage; a stop already past the entry is left alone. That matches the `settings.env` comment. Differences to live (read): live checks the mark every 5 min (`futures.rs:510-517`), the lab uses the 4h bar's high/low (sees every tick extreme, but applies it only from the next bar).
3. **LAB_KEEP_PCT / LAB_KEEP_FROM:** `keep_share` (`lab.rs:897-917`): peak = best price move since entry (bar extreme, vs the fill price); if `peak/entry*100 >= LAB_KEEP_FROM` (price percent, not ROI) the stop is at least `entry +/- LAB_KEEP_PCT/100 * peak`. So LAB_KEEP_PCT=50, LAB_KEEP_FROM=2.5 is exactly "from 2.5 % in price keep 50 % of the best gain". Caveat: it is only called from `effective_stop` (`lab.rs:871-895`), which returns early when TRAILING_STOP_ATR is 0 (`:872`), so keep needs the trail on. Live keep uses the mark at 5-min polls (`futures.rs:1174-1215`), lab the bar extremes, so the lab's "best gain" is slightly higher than what 5-min polls see.
4. **Trail / lock / 1h gate: present.** Trail: `effective_stop` = chandelier `extreme -/+ TRAILING_STOP_ATR * ATR_at_entry`, never looser than the stop (`lab.rs:871-895`); no target when trailing (`exit_on_bar` `:780-`). DIFFERENCE: the lab fixes the ATR at entry, live uses the current trend ATR each poll and moves only if the stop improves by 0.1 ATR (`futures.rs:518-540`, `TRAIL_MIN_STEP_ATR`); the lab comment says "as the live executor does", which does not match what I read. Lock: `lock_on_extreme` (`lab.rs:933-`) on every closed 4h bar with daily RSI(14) (`snap.rsi_14`, trend candles incl. the forming day), sells LOCK_PCT once if the close is in profit (taker + slippage); live `lock_due` (`futures.rs:1342-1362`) is the same rule on the 5-min mark. 1h gate: `timing_blocks` (`lab.rs:919-931`) with RSI(14) of the last closed hours at the signal bar's close (`:562-575`); it is checked once, at the signal bar close. Live re-checks every cycle (`futures.rs:1470-1476`: "a held-back entry can still come"), so the lab misses entries that live could take later in the same 4h bar (not measured). The lab only needs >= 30 closed hours; before that the gate is off (`closed_hour >= 30`).
5. **Costs (futures):** taker fee 5 bps, maker fee 2 bps (`src/costs.rs:17-18`, `futures_from_env` `:46`), slippage 5 bps per market fill (`:15`, `buy_fill/sell_fill` `:75-87`). Entry (close + slippage, taker), stop exits (taker + slippage; gap through the stop fills at the open), signal exits (close + slippage, taker), lock (taker). Round trip about 20 bps of notional (about 0.021 R at the median 9.6 % stop). Funding: the archive's real 8h funding rates are applied on the open notional at each settlement, marked at the bar close (`lab.rs:525-529`, `accrue_funding` `:665-670`), longs pay positive rates, shorts receive. No spread beyond the slippage, no partial fills.
6. **ret vs RISK and LEVERAGE:** notional = `risk_per_trade / stop_pct`, capped at `0.95 * leverage` x equity (`lab.rs:712`, `MAX_NOTIONAL_FRACTION` `:57`); `ret` = net pnl / equity, so it is linear in risk when the cap does not bind. **Verified**: E, 10 pairs, window 0, risk 1 % vs 2 %: identical trade lists (345 = 345 rows, same symbol/side/entry/exit), max |ret1/0.01 - ret2/0.02| = 3.3e-16 at LEVERAGE=2, and 3.3e-16 on 341 trades at LEVERAGE=5. The cap does not bind at 2x (min stop 2.95 % -> notional 0.34 x equity at 1 % risk). A liquidation rule DOES change results: see section 0.1 (30x: no trades; 5x: -4 of 345). Gaps past the liquidation price fill at it (`exit_on_bar`).
7. **Open trade at window end:** marked to the last close and emitted as a trade (`lab.rs:645-661`; reason `end` in my CSV). IS/OOS: only a flag `out_of_sample = entry >= first + 70 % of the window` (`lab.rs:466`, `:1054`); nothing is dropped, my CSV carries it. Only bars with `close_time <= now` are used (`closed_only`).
8. **One slot per symbol and strategy, no cross-symbol limit.** `open: Vec<Option<OpenTrade>>` indexed by strategy (`lab.rs:468`); an entry is evaluated only in the `None` arm (`:598`), so no new entry while a trade on that symbol/strategy is open, and long and short share the slot. A stop-out and a re-entry on the same bar close are possible. `simulate` runs one symbol at a time (`:254-290`), so nothing limits positions across symbols: the slot limit is applied in my sizing step.

Other differences I noticed but did NOT measure: the lab enters at the closed signal bar's close price (live: market order at the next poll); intrabar order within a 4h bar is resolved as "stop first"; the lab's isolated liquidation vs live cross (section 0.1); live margin cap `0.95*lev*equity/slots` (`futures.rs:763-767`) is not in the lab (T3c below shows it makes no difference to the bootstrap at f up to 40 %).

## 2. Answer in short

* With the real lab (signal exit, real funding, 10 bps per market fill) the edge is thin: avg R per trade, month-block bootstrap 95 % CI: E 4 pairs +0.060 [-0.023, +0.135], E 10 pairs +0.026 [-0.024, +0.070]; B 4p +0.162 [+0.024, +0.304]; A 4p +0.135 [-0.039, +0.310]; B 10p +0.071, A 10p +0.067. E is not distinguishable from zero on 10 pairs. B minus E on 4 pairs is +0.021..+0.199 (the keep rule costs R in this lab); A minus E includes zero.
* E on 10 pairs: P(goal 24m) peaks at 13-14 % (f=20-25 %) with 53-71 % ruin (bootstrap, all months). The Python study's 33 % / 41 % does not reproduce. E on 4 pairs: 9 % at f=20 / 31 % ruin, best 14 % at f=40 with 81 % ruin.
* Best of the three in the lab: B (no keep) on 4 pairs: 22 % goal / 20 % ruin at f=20 (all months), 27 % / 15 % in the 2023+ pool. A on 4 pairs: 22 % / 58 % ruin at f=20.
* Rolling starts (real order of events, 48 start months for 24m windows, strongly overlapping) are far worse than the bootstrap: E 10p never reaches 1000 in 24 months at f<=20 (0 % goal, 58 % ruin at f=15). The bootstrap reuses the 2021 bull months; rolling windows cannot.

## 3. Tables

Conventions: R = ret/0.01 (risk 1 %); entry date 2020-12-27 .. 2026-12-08; "4p" = BTC, ETH, BNB, XRP; "10p" = all ten; period by entry date; max loss streak in exit order; avg hold in days.

## T1a. Variant x universe (entry 2020-12-27 .. 2026-12-08, lab, USDT perps, leverage setting 2, risk 1%, R=ret/0.01)
| set | n | win % | avg R | median R | PF | total R | max loss streak | p10 | p50 | p90 | avg hold d |
|---|---|---|---|---|---|---|---|---|---|---|---|
| E 4p | 426 | 66.4 | +0.060 | +0.15 | 1.28 | +25.7 | 8 | -0.99 | +0.15 | +0.61 | 1.6 |
| B 4p | 346 | 31.8 | +0.162 | -0.02 | 1.65 | +56.0 | 18 | -1.01 | -0.02 | +1.43 | 2.7 |
| A 4p | 435 | 36.6 | +0.135 | -0.27 | 1.36 | +58.6 | 13 | -1.02 | -0.27 | +1.84 | 3.7 |
| E 10p | 1164 | 65.2 | +0.026 | +0.13 | 1.13 | +30.7 | 11 | -0.86 | +0.13 | +0.55 | 1.3 |
| B 10p | 964 | 25.1 | +0.071 | -0.02 | 1.33 | +68.5 | 26 | -0.87 | -0.02 | +1.00 | 2.2 |
| A 10p | 1112 | 36.8 | +0.067 | -0.28 | 1.18 | +74.3 | 17 | -1.01 | -0.28 | +1.56 | 3.6 |

## T1b. Long / short
| set | n | win % | avg R | median R | PF | total R | max loss streak | p10 | p50 | p90 | avg hold d |
|---|---|---|---|---|---|---|---|---|---|---|---|
| E 4p long | 262 | 68.3 | +0.097 | +0.18 | 1.43 | +25.5 | 7 | -1.02 | +0.18 | +0.71 | 1.7 |
| E 4p short | 164 | 63.4 | +0.001 | +0.14 | 1.01 | +0.2 | 4 | -0.86 | +0.14 | +0.52 | 1.3 |
| B 4p long | 214 | 34.1 | +0.151 | -0.03 | 1.60 | +32.4 | 11 | -1.02 | -0.03 | +1.21 | 2.7 |
| B 4p short | 132 | 28.0 | +0.179 | -0.02 | 1.74 | +23.7 | 16 | -1.01 | -0.02 | +1.59 | 2.7 |
| A 4p long | 254 | 37.0 | +0.167 | -0.29 | 1.43 | +42.4 | 11 | -1.03 | -0.29 | +1.93 | 3.6 |
| A 4p short | 181 | 35.9 | +0.089 | -0.26 | 1.25 | +16.2 | 14 | -0.95 | -0.26 | +1.64 | 3.8 |
| E 10p long | 667 | 65.5 | +0.026 | +0.14 | 1.11 | +17.0 | 6 | -1.02 | +0.14 | +0.59 | 1.3 |
| E 10p short | 497 | 64.8 | +0.028 | +0.12 | 1.17 | +13.7 | 9 | -0.70 | +0.12 | +0.49 | 1.3 |
| B 10p long | 552 | 25.7 | +0.054 | -0.03 | 1.22 | +29.7 | 19 | -1.02 | -0.03 | +0.95 | 2.0 |
| B 10p short | 412 | 24.3 | +0.094 | -0.02 | 1.51 | +38.8 | 22 | -0.75 | -0.02 | +1.10 | 2.5 |
| A 10p long | 591 | 36.0 | +0.083 | -0.32 | 1.20 | +49.1 | 16 | -1.02 | -0.32 | +1.70 | 3.2 |
| A 10p short | 521 | 37.6 | +0.048 | -0.24 | 1.15 | +25.2 | 15 | -0.86 | -0.24 | +1.37 | 4.1 |

## T1c. By period (entry date)
| set | n | win % | avg R | median R | PF | total R | max loss streak | p10 | p50 | p90 | avg hold d |
|---|---|---|---|---|---|---|---|---|---|---|---|
| E 4p 2020-12..2022-12 | 172 | 70.9 | +0.035 | +0.13 | 1.19 | +6.1 | 6 | -0.82 | +0.13 | +0.42 | 1.2 |
| E 4p 2023-01..2024-12 | 129 | 62.0 | +0.057 | +0.23 | 1.22 | +7.3 | 8 | -1.02 | +0.23 | +0.77 | 1.9 |
| E 4p 2025-01..2026-12 | 125 | 64.8 | +0.098 | +0.18 | 1.44 | +12.3 | 5 | -0.93 | +0.18 | +0.70 | 1.7 |
| B 4p 2020-12..2022-12 | 143 | 24.5 | +0.086 | -0.02 | 1.40 | +12.4 | 18 | -0.82 | -0.02 | +0.98 | 2.1 |
| B 4p 2023-01..2024-12 | 106 | 37.7 | +0.102 | -0.04 | 1.35 | +10.8 | 9 | -1.02 | -0.04 | +1.19 | 3.0 |
| B 4p 2025-01..2026-12 | 97 | 36.1 | +0.339 | -0.02 | 2.36 | +32.9 | 9 | -0.99 | -0.02 | +1.82 | 3.3 |
| A 4p 2020-12..2022-12 | 152 | 36.8 | +0.125 | -0.22 | 1.35 | +19.0 | 12 | -0.97 | -0.22 | +2.23 | 3.6 |
| A 4p 2023-01..2024-12 | 151 | 35.1 | +0.060 | -0.33 | 1.15 | +9.1 | 12 | -1.03 | -0.33 | +1.70 | 3.5 |
| A 4p 2025-01..2026-12 | 132 | 37.9 | +0.231 | -0.23 | 1.65 | +30.4 | 12 | -0.98 | -0.23 | +1.84 | 4.0 |
| E 10p 2020-12..2022-12 | 442 | 67.9 | +0.032 | +0.11 | 1.20 | +14.0 | 11 | -0.73 | +0.11 | +0.43 | 1.1 |
| E 10p 2023-01..2024-12 | 377 | 62.1 | +0.004 | +0.15 | 1.01 | +1.3 | 6 | -1.01 | +0.15 | +0.61 | 1.5 |
| E 10p 2025-01..2026-12 | 345 | 65.2 | +0.045 | +0.14 | 1.22 | +15.4 | 7 | -0.85 | +0.14 | +0.64 | 1.4 |
| B 10p 2020-12..2022-12 | 371 | 20.5 | +0.051 | -0.02 | 1.30 | +19.1 | 27 | -0.72 | -0.02 | +0.64 | 1.7 |
| B 10p 2023-01..2024-12 | 318 | 26.4 | +0.030 | -0.03 | 1.11 | +9.7 | 21 | -1.02 | -0.03 | +1.00 | 2.3 |
| B 10p 2025-01..2026-12 | 275 | 29.8 | +0.144 | -0.02 | 1.67 | +39.7 | 17 | -0.86 | -0.02 | +1.21 | 2.7 |
| A 10p 2020-12..2022-12 | 374 | 38.5 | +0.082 | -0.25 | 1.23 | +30.5 | 16 | -0.97 | -0.25 | +1.62 | 3.6 |
| A 10p 2023-01..2024-12 | 389 | 34.4 | +0.044 | -0.32 | 1.11 | +17.2 | 14 | -1.02 | -0.32 | +1.60 | 3.4 |
| A 10p 2025-01..2026-12 | 349 | 37.5 | +0.076 | -0.23 | 1.22 | +26.6 | 16 | -0.97 | -0.23 | +1.36 | 4.0 |

## T1d. Per symbol (E and A, all 10 pairs)
| set | n | win % | avg R | median R | PF | total R | max loss streak | p10 | p50 | p90 | avg hold d |
|---|---|---|---|---|---|---|---|---|---|---|---|
| E BTCUSDT | 92 | 59.8 | -0.022 | +0.13 | 0.92 | -2.0 | 5 | -1.01 | +0.13 | +0.74 | 1.9 |
| E ETHUSDT | 113 | 64.6 | +0.051 | +0.13 | 1.22 | +5.8 | 3 | -0.98 | +0.13 | +0.49 | 1.8 |
| E BNBUSDT | 113 | 75.2 | +0.167 | +0.23 | 1.99 | +18.9 | 3 | -0.90 | +0.23 | +0.76 | 1.4 |
| E XRPUSDT | 108 | 64.8 | +0.027 | +0.14 | 1.13 | +3.0 | 4 | -0.84 | +0.14 | +0.58 | 1.2 |
| E SOLUSDT | 149 | 68.5 | +0.055 | +0.14 | 1.36 | +8.1 | 4 | -0.70 | +0.14 | +0.45 | 1.1 |
| E DOGEUSDT | 86 | 69.8 | +0.141 | +0.15 | 1.95 | +12.1 | 5 | -0.69 | +0.15 | +0.68 | 1.0 |
| E ADAUSDT | 133 | 67.7 | +0.019 | +0.12 | 1.10 | +2.6 | 4 | -0.87 | +0.12 | +0.52 | 1.2 |
| E LINKUSDT | 137 | 59.1 | -0.033 | +0.10 | 0.84 | -4.5 | 4 | -0.77 | +0.10 | +0.45 | 1.2 |
| E AVAXUSDT | 122 | 63.9 | -0.016 | +0.11 | 0.92 | -2.0 | 4 | -1.01 | +0.11 | +0.38 | 1.0 |
| E LTCUSDT | 111 | 58.6 | -0.102 | +0.09 | 0.61 | -11.3 | 4 | -1.01 | +0.09 | +0.39 | 1.4 |
| A BTCUSDT | 100 | 36.0 | +0.145 | -0.27 | 1.38 | +14.5 | 11 | -1.03 | -0.27 | +1.99 | 4.2 |
| A ETHUSDT | 110 | 34.5 | +0.075 | -0.31 | 1.18 | +8.2 | 7 | -1.02 | -0.31 | +1.31 | 4.2 |
| A BNBUSDT | 114 | 36.8 | +0.204 | -0.25 | 1.55 | +23.3 | 6 | -1.00 | -0.25 | +1.84 | 3.2 |
| A XRPUSDT | 111 | 38.7 | +0.113 | -0.26 | 1.32 | +12.6 | 7 | -1.01 | -0.26 | +1.65 | 3.2 |
| A SOLUSDT | 115 | 40.9 | +0.134 | -0.13 | 1.41 | +15.4 | 6 | -0.91 | -0.13 | +1.76 | 3.8 |
| A DOGEUSDT | 106 | 39.6 | +0.121 | -0.28 | 1.33 | +12.9 | 7 | -1.01 | -0.28 | +1.56 | 3.3 |
| A ADAUSDT | 116 | 35.3 | +0.064 | -0.28 | 1.18 | +7.4 | 6 | -1.01 | -0.28 | +1.34 | 3.8 |
| A LINKUSDT | 111 | 37.8 | +0.001 | -0.30 | 1.00 | +0.2 | 7 | -0.90 | -0.30 | +1.13 | 3.7 |
| A AVAXUSDT | 118 | 35.6 | -0.044 | -0.34 | 0.88 | -5.2 | 6 | -1.01 | -0.34 | +1.12 | 3.4 |
| A LTCUSDT | 111 | 32.4 | -0.134 | -0.36 | 0.66 | -14.9 | 16 | -0.94 | -0.36 | +0.90 | 3.7 |

## Exit reasons (E, 10 pairs)
reason
stop      980
signal    184

## T2. Lab vs Python study, same variant letter, entry 2020-12-27 .. 2026-11-21
| variant | universe | source | n | win % | avg R | PF | total R |
|---|---|---|---|---|---|---|---|
| A | 4 | lab | 430 | 36.0 | +0.131 | 1.35 | +56.2 |
| A | 4 | python | 356 | 37.4 | +0.203 | 1.45 | +72.2 |
| B | 4 | lab | 341 | 31.4 | +0.162 | 1.66 | +55.3 |
| B | 4 | python | 484 | 21.3 | +0.116 | 1.46 | +56.0 |
| E | 4 | lab | 420 | 66.4 | +0.059 | 1.28 | +25.0 |
| E | 4 | python | 583 | 76.0 | +0.084 | 1.37 | +48.9 |
| A | 10 | lab | 1099 | 36.6 | +0.067 | 1.18 | +74.1 |
| A | 10 | python | 873 | 39.6 | +0.144 | 1.33 | +125.8 |
| B | 10 | lab | 957 | 25.0 | +0.072 | 1.33 | +68.7 |
| E | 10 | lab | 1153 | 65.5 | +0.028 | 1.14 | +32.3 |
| E | 10 | python | 1632 | 78.6 | +0.057 | 1.31 | +92.4 |



(Python variants: A = trail only = lab A; E = BE+keep+lock+1h gate = lab E; the Python B is BE only (no lock, no gate, no keep) and has NO equal in the lab, whose B = E minus keep. Python 10-pair trades exist only for A, C, E.)

### T2 paragraph: what the signal exit and other differences change

Same letter, same date range, the lab gives lower avg R and fewer wins than the Python engine for A and E: A 4p +0.131 (n=430, win 36 %) vs +0.203 (356, 37 %); A 10p +0.067 vs +0.144; E 4p +0.059 (420, win 66 %) vs +0.084 (583, win 76 %); E 10p +0.028 vs +0.057. Ranking is the same in direction for 4 pairs (A > E) but the gaps shrink and the lab's CI for A-E includes zero ([-0.053, +0.214] on 4p). Measured on the lab alone with `LAB_NO_SIGNAL_EXIT=1` (main windows only, 10 pairs, no gap fillers): A with signal exit n=1099, avg R +0.067, hold 3.6 d; A without n=852, +0.099, hold 8.8 d; E with n=1155, +0.027, hold 1.3 d; E without n=1136, +0.020, 1.7 d. So the signal exit mostly CUTS trades short and multiplies trades in A (52 % of A trades end by signal, avg -0.15 R, against +0.30 R for stop exits) and costs about 0.03 R per trade there; in E it is only 16 % of trades (avg -0.56 R) and its effect on the average is small (+0.007), but it shortens holds and gives more re-entries. The signal exit therefore does not explain the whole Python-vs-lab gap; the remaining differences, which I did not isolate one by one, are: costs (lab ~20 bps round trip plus real funding; Python 14 bps, no funding), entry at the signal bar's close with slippage vs next-bar open, 4h-bar path (stop wins ties, trail updates once per 4h bar) vs Python's 1h path, ATR fixed at entry in both, Python's 1h-gate retries (3 retries) vs one check in the lab, Python allowing a long and a short on a symbol at the same time (lab: one slot), different data window start (lab 2020-12-27, Python 2020-08). Python E also shows far more trades (583 vs 420 on 4p), consistent with more entries through the gate retries and separate long/short slots.

## Month-block bootstrap 95% CI of avg R per trade (4000 resamples of calendar months)

| set | avg R | 95% CI |
|---|---|---|
| E 4p | +0.060 | [-0.023, +0.135] |
| B 4p | +0.162 | [+0.024, +0.304] |
| A 4p | +0.135 | [-0.039, +0.310] |
| E 10p | +0.026 | [-0.024, +0.070] |
| B 10p | +0.071 | [-0.011, +0.152] |
| A 10p | +0.067 | [-0.050, +0.186] |
| A minus E, 4p | | [-0.053, +0.214] |
| B minus E, 4p | | [+0.021, +0.199] |
| A minus B, 4p | | [-0.120, +0.068] |
| A minus E, 10p | | [-0.046, +0.134] |
| B minus E, 10p | | [-0.005, +0.096] |
| A minus B, 10p | | [-0.069, +0.064] |

## Signal-exit ablation (LAB_NO_SIGNAL_EXIT=1), main windows only (no gap fillers), 10 pairs

| variant | signal exit | n | win % | avg R | PF | total R | avg hold d |
|---|---|---|---|---|---|---|---|
| E | on | 1155 | 65.2 | +0.027 | 1.13 | +31.2 | 1.3 |
| E | off | 1136 | 68.5 | +0.020 | 1.09 | +23.1 | 1.7 |
| A | on | 1099 | 36.6 | +0.067 | 1.18 | +73.8 | 3.6 |
| A | off | 852 | 37.7 | +0.099 | 1.21 | +84.3 | 8.8 |

Exit signal share: 0.158 of E trades (10p); signal-exit avg R E: -0.563, stop-exit avg R E: 0.137
A: signal share 0.522, signal avg R -0.149, stop avg R 0.304

## Trades per window (E,B,A; incl. gap fillers as win<0)

win  -1430  -700    0      730    1460
var                                   
A       10      3    349    390    360
B        7      1    275    321    360
E        8      1    345    380    430

stop_pct (initial stop distance / entry), E: {'count': 1164.0, 'mean': 0.1033, 'std': 0.045, 'min': 0.0295, '25%': 0.075, '50%': 0.0962, '75%': 0.1214, 'max': 0.3876}

## 4. Sizing (T3, T4, T5)

Method as `swing2/run5.py` (`simpath`/`boot` copied into `simlib.py`, extended with two per-trade options that are off in T3/T5): start 65, goal 1000, ruin below 12, equity change at exit = f x equity_at_entry x R, trade skipped when max_open positions are open, ties in the given symbol order, month-block bootstrap (calendar months by entry month, whole months resampled, 2000 paths, 24 slots of 31 days, horizon 12 = first 12 draws), pools "all" = 2021-01..2026-11 (71 months; the Python study used 2020-09..; Dec 2020 and Dec 2026 are partial and left out) and 2023-01..2026-11 (47 months). Rolling starts: first of each month 2021-01.. where the window fits before 2026-12-01 (12m: 60 starts, 24m: 48 starts). P(goal) = equity >= 1000 at any trade exit in the horizon; P(ruin) = equity < 12 at a trade exit first. Final-equity quartiles come from the run that does not stop at the goal (ruined paths still stop, ~10-12). Trades still open at the horizon are not counted. Bootstrap sampling error is about +/-1 point at 2000 paths.

## T3a. Month-block bootstrap (2000 paths); P(goal)/P(ruin) in %, final equity median [p25-p75] from the run that does not stop at the goal

**pool all 2021-01..2026-11, horizon 12 months, max_open 2** (cell: P(goal)/P(ruin) | median [p25-p75] USDC)

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 73 [58-90] | 0/0 74 [49-113] | 1/3 70 [38-132] | 3/13 60 [25-137] | 5/28 47 [12-131] | 7/42 25 [11-110] | 11/67 11 [9-42] |
| E / 10p | 0/0 73 [56-99] | 0/1 71 [42-126] | 2/14 60 [26-136] | 5/31 40 [12-128] | 8/50 12 [11-95] | 9/65 11 [10-48] | 10/84 10 [9-11] |
| B / 4p | 0/0 85 [67-109] | 0/0 96 [62-155] | 2/3 97 [51-194] | 6/10 88 [38-216] | 9/20 74 [22-214] | 11/32 51 [11-194] | 15/57 12 [10-106] |
| B / 10p | 0/0 86 [63-117] | 1/1 93 [52-164] | 5/9 83 [35-188] | 8/24 60 [13-182] | 11/42 31 [11-143] | 12/58 12 [10-84] | 10/82 10 [9-12] |
| A / 4p | 0/0 80 [54-120] | 3/5 79 [38-166] | 9/22 62 [17-184] | 12/40 35 [11-160] | 15/54 12 [11-112] | 16/67 11 [10-53] | 15/80 10 [8-11] |
| A / 10p | 0/0 71 [48-113] | 4/11 56 [27-131] | 8/38 29 [12-108] | 10/60 12 [11-58] | 10/76 11 [10-12] | 10/84 11 [10-12] | 9/90 10 [8-11] |

**pool all 2021-01..2026-11, horizon 12 months, max_open 3** (cell: P(goal)/P(ruin) | median [p25-p75] USDC)

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 74 [58-94] | 0/0 76 [48-119] | 1/5 71 [35-136] | 3/18 60 [22-138] | 6/34 40 [11-126] | 9/49 15 [11-103] | 12/73 10 [7-15] |
| E / 10p | 0/0 75 [55-103] | 1/3 71 [39-136] | 4/20 55 [19-146] | 7/42 27 [11-126] | 9/60 12 [11-73] | 10/73 11 [10-15] | 11/87 9 [6-11] |
| B / 4p | 0/0 85 [64-113] | 0/0 95 [55-158] | 3/6 93 [43-190] | 8/16 78 [26-202] | 10/29 55 [12-192] | 12/44 26 [11-156] | 14/67 10 [8-41] |
| B / 10p | 0/0 84 [60-122] | 1/3 85 [45-167] | 5/16 70 [25-178] | 9/36 38 [12-150] | 11/56 12 [11-90] | 11/71 11 [10-25] | 10/87 9 [6-11] |
| A / 4p | 0/0 75 [48-120] | 4/12 65 [28-153] | 9/35 40 [12-144] | 12/54 12 [11-96] | 14/67 11 [10-45] | 14/78 11 [9-12] | 13/85 9 [7-11] |
| A / 10p | 0/0 76 [48-127] | 6/17 58 [23-149] | 11/45 20 [11-108] | 12/69 12 [11-35] | 11/81 11 [10-12] | 11/86 11 [9-11] | 9/91 9 [7-11] |

**pool all 2021-01..2026-11, horizon 24 months, max_open 2** (cell: P(goal)/P(ruin) | median [p25-p75] USDC)

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 83 [60-113] | 1/2 88 [47-162] | 5/14 78 [30-194] | 9/31 52 [12-194] | 12/49 15 [11-149] | 13/63 11 [10-79] | 14/81 10 [8-11] |
| E / 10p | 0/0 87 [58-126] | 3/8 83 [38-177] | 9/31 53 [12-174] | 13/53 12 [11-116] | 14/71 11 [10-30] | 14/81 11 [10-12] | 10/89 10 [8-11] |
| B / 4p | 0/0 113 [79-162] | 5/1 153 [76-296] | 15/8 161 [57-413] | 22/20 132 [27-459] | 25/35 77 [11-391] | 25/49 13 [10-255] | 22/71 11 [9-12] |
| B / 10p | 0/0 119 [76-185] | 9/4 140 [61-319] | 19/20 108 [24-368] | 21/41 43 [11-275] | 20/60 12 [11-118] | 18/74 11 [10-12] | 11/88 10 [8-11] |
| A / 4p | 1/0 103 [59-184] | 13/15 98 [30-295] | 20/39 48 [12-292] | 22/58 12 [11-164] | 22/70 11 [10-33] | 20/77 11 [10-12] | 16/83 10 [8-11] |
| A / 10p | 2/1 86 [48-161] | 11/28 53 [12-190] | 15/60 12 [11-86] | 14/77 11 [11-12] | 12/85 11 [10-12] | 11/89 11 [10-11] | 9/91 9 [8-11] |

**pool all 2021-01..2026-11, horizon 24 months, max_open 3** (cell: P(goal)/P(ruin) | median [p25-p75] USDC)

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 86 [61-120] | 1/2 93 [47-176] | 7/17 77 [26-208] | 11/36 45 [11-194] | 14/54 12 [11-129] | 15/68 11 [10-44] | 14/84 9 [5-11] |
| E / 10p | 0/0 89 [56-138] | 5/12 81 [31-193] | 12/41 38 [12-174] | 15/62 12 [11-79] | 15/77 11 [10-12] | 13/84 11 [9-12] | 11/89 9 [5-10] |
| B / 4p | 0/0 114 [76-171] | 7/2 142 [66-299] | 16/14 134 [40-392] | 22/30 90 [12-389] | 23/47 24 [11-278] | 22/62 11 [10-122] | 18/79 9 [5-11] |
| B / 10p | 0/0 118 [70-191] | 10/9 122 [44-306] | 18/33 72 [12-297] | 19/56 12 [11-143] | 17/73 11 [10-14] | 15/83 11 [10-12] | 10/89 9 [5-11] |
| A / 4p | 1/1 90 [48-168] | 12/28 62 [12-212] | 18/53 12 [11-146] | 18/71 11 [11-30] | 18/79 11 [10-12] | 16/84 10 [9-11] | 13/87 9 [7-11] |
| A / 10p | 4/3 100 [51-210] | 16/36 51 [12-237] | 17/66 12 [11-69] | 15/81 11 [11-12] | 12/87 11 [10-12] | 12/88 10 [9-11] | 9/91 9 [7-11] |

**pool 2023-01..2026-11, horizon 12 months, max_open 2** (cell: P(goal)/P(ruin) | median [p25-p75] USDC)

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 74 [61-91] | 0/0 78 [53-114] | 0/3 76 [43-131] | 2/11 66 [30-137] | 4/24 52 [13-132] | 6/38 33 [11-115] | 9/64 11 [9-51] |
| E / 10p | 0/0 67 [51-87] | 0/3 58 [34-95] | 1/20 42 [18-91] | 2/43 22 [11-71] | 3/64 12 [11-39] | 4/78 11 [10-12] | 4/93 10 [8-11] |
| B / 4p | 0/0 90 [71-117] | 0/0 107 [69-173] | 3/2 113 [61-226] | 7/7 109 [48-263] | 11/16 95 [30-279] | 13/28 70 [12-260] | 15/50 12 [10-171] |
| B / 10p | 0/0 84 [61-115] | 1/2 86 [47-153] | 3/14 70 [28-162] | 7/32 44 [12-139] | 8/51 12 [11-92] | 8/66 11 [10-40] | 7/88 10 [9-11] |
| A / 4p | 0/0 86 [61-127] | 2/2 89 [47-185] | 8/16 74 [28-219] | 12/34 47 [12-204] | 14/51 12 [11-157] | 16/64 11 [10-85] | 15/79 10 [8-12] |
| A / 10p | 0/0 72 [48-115] | 3/12 58 [26-135] | 7/39 29 [12-114] | 9/62 12 [11-60] | 10/76 11 [10-12] | 9/85 11 [10-12] | 8/91 10 [7-11] |

**pool 2023-01..2026-11, horizon 12 months, max_open 3** (cell: P(goal)/P(ruin) | median [p25-p75] USDC)

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 76 [61-96] | 0/0 81 [53-126] | 1/5 77 [41-144] | 3/14 67 [27-153] | 6/29 48 [12-142] | 8/45 23 [11-118] | 11/71 10 [8-25] |
| E / 10p | 0/0 74 [54-101] | 0/4 67 [37-126] | 2/23 49 [16-129] | 5/46 22 [11-101] | 8/65 12 [10-51] | 8/79 11 [10-12] | 9/89 9 [4-11] |
| B / 4p | 0/0 93 [70-126] | 1/0 110 [65-192] | 6/4 113 [54-247] | 10/12 103 [38-287] | 13/24 79 [15-282] | 16/38 45 [11-244] | 18/62 11 [8-103] |
| B / 10p | 0/0 91 [63-133] | 2/3 92 [46-186] | 8/18 72 [22-198] | 11/39 35 [11-158] | 12/57 12 [11-91] | 12/73 11 [10-18] | 10/88 9 [6-11] |
| A / 4p | 0/0 80 [54-128] | 3/7 74 [35-176] | 8/29 48 [12-182] | 12/49 16 [11-139] | 13/65 11 [10-63] | 13/76 11 [9-12] | 13/85 9 [7-11] |
| A / 10p | 0/0 78 [48-136] | 6/20 57 [19-165] | 10/49 14 [11-119] | 11/71 11 [11-28] | 9/84 11 [10-12] | 8/90 10 [9-11] | 7/93 9 [6-11] |

**pool 2023-01..2026-11, horizon 24 months, max_open 2** (cell: P(goal)/P(ruin) | median [p25-p75] USDC)

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 85 [64-116] | 1/1 93 [53-167] | 4/11 84 [36-197] | 8/27 63 [12-201] | 11/44 29 [11-158] | 13/60 11 [10-90] | 13/80 10 [8-12] |
| E / 10p | 0/0 68 [47-99] | 1/16 49 [23-104] | 4/46 19 [11-77] | 5/70 11 [11-25] | 6/85 11 [10-12] | 6/92 11 [10-12] | 4/96 10 [8-11] |
| B / 4p | 0/0 133 [91-184] | 6/0 196 [98-361] | 18/5 230 [84-540] | 27/15 208 [51-648] | 30/27 137 [12-621] | 30/42 55 [11-471] | 25/66 11 [9-81] |
| B / 10p | 0/0 112 [71-171] | 7/7 115 [47-261] | 15/29 71 [12-251] | 17/51 12 [11-143] | 15/70 11 [10-32] | 13/82 11 [10-12] | 8/92 10 [8-11] |
| A / 4p | 1/0 117 [71-202] | 14/9 129 [49-357] | 22/29 87 [12-403] | 25/50 12 [11-258] | 23/65 12 [11-75] | 21/76 11 [10-12] | 16/84 10 [7-11] |
| A / 10p | 1/2 84 [47-160] | 11/29 50 [12-181] | 14/61 12 [11-85] | 14/78 11 [11-12] | 12/86 11 [10-12] | 10/90 11 [9-11] | 8/92 9 [7-11] |

**pool 2023-01..2026-11, horizon 24 months, max_open 3** (cell: P(goal)/P(ruin) | median [p25-p75] USDC)

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 91 [66-125] | 1/2 102 [54-187] | 6/13 93 [34-227] | 11/31 62 [12-220] | 15/47 20 [11-164] | 15/65 11 [10-74] | 14/82 9 [6-11] |
| E / 10p | 0/0 85 [55-131] | 4/15 72 [28-166] | 10/44 28 [11-136] | 12/66 12 [11-49] | 13/81 11 [10-12] | 11/88 10 [9-11] | 9/91 9 [0-10] |
| B / 4p | 0/0 140 [91-209] | 11/1 208 [92-425] | 23/8 226 [70-625] | 31/21 173 [28-713] | 32/37 83 [11-560] | 29/53 12 [10-336] | 24/73 10 [6-12] |
| B / 10p | 1/0 130 [77-222] | 14/10 137 [49-356] | 22/34 67 [12-326] | 22/57 12 [11-149] | 19/74 11 [10-12] | 15/83 11 [10-12] | 10/90 9 [6-11] |
| A / 4p | 1/0 108 [59-192] | 13/19 95 [26-282] | 19/46 27 [11-219] | 20/65 12 [11-69] | 18/78 11 [10-12] | 15/84 10 [9-11] | 13/87 9 [7-11] |
| A / 10p | 4/4 98 [49-212] | 17/38 45 [12-219] | 18/69 12 [11-46] | 14/83 11 [11-12] | 11/89 11 [10-11] | 8/91 10 [9-11] | 7/93 9 [6-11] |

## T3b. Rolling starts (1st of each month, windows that fit data 2021-01..2026-11); cell as above; n starts: 12m=60, 24m=48


**horizon 12 months, max_open 2**

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 68 [57-83] | 0/0 67 [47-95] | 0/8 62 [35-100] | 0/15 53 [22-99] | 2/32 37 [11-94] | 2/53 12 [11-81] | 3/77 10 [8-12] |
| E / 10p | 0/0 72 [56-87] | 0/0 69 [40-99] | 0/20 56 [20-92] | 0/35 33 [12-81] | 0/50 13 [11-66] | 3/70 11 [10-28] | 7/85 10 [9-12] |
| B / 4p | 0/0 82 [61-103] | 0/0 92 [53-137] | 0/0 88 [42-161] | 0/13 67 [31-168] | 2/23 44 [18-157] | 3/38 22 [11-139] | 5/68 11 [10-48] |
| B / 10p | 0/0 77 [56-109] | 0/0 80 [43-143] | 0/12 61 [25-152] | 0/28 39 [12-139] | 2/48 15 [11-111] | 3/67 11 [10-45] | 5/88 10 [9-12] |
| A / 4p | 0/0 73 [55-109] | 0/0 69 [40-134] | 0/13 55 [24-130] | 2/43 26 [11-111] | 2/60 12 [10-71] | 2/73 11 [10-16] | 2/88 9 [7-11] |
| A / 10p | 0/0 74 [52-92] | 0/15 59 [31-87] | 0/23 38 [15-64] | 2/50 13 [11-34] | 3/77 11 [11-12] | 2/95 10 [9-11] | 5/95 9 [7-10] |

**horizon 12 months, max_open 3**

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 70 [56-87] | 0/0 69 [45-104] | 0/10 60 [32-106] | 0/18 49 [21-100] | 0/38 32 [11-81] | 2/57 12 [10-50] | 7/85 9 [7-11] |
| E / 10p | 0/0 73 [56-91] | 0/0 65 [41-104] | 0/17 45 [20-100] | 0/47 20 [11-80] | 2/63 11 [10-39] | 7/77 11 [10-12] | 8/92 9 [6-10] |
| B / 4p | 0/0 80 [60-104] | 0/0 86 [49-138] | 0/8 82 [35-150] | 0/18 66 [23-145] | 0/27 44 [12-121] | 0/50 13 [11-70] | 0/85 10 [8-11] |
| B / 10p | 0/0 77 [53-126] | 0/0 70 [36-171] | 7/28 46 [12-174] | 12/45 17 [11-126] | 12/65 12 [11-76] | 8/77 11 [10-12] | 7/93 9 [5-10] |
| A / 4p | 0/0 68 [48-97] | 0/5 55 [29-101] | 0/33 34 [12-84] | 2/58 12 [11-56] | 2/75 11 [10-12] | 2/78 11 [10-12] | 2/98 9 [8-10] |
| A / 10p | 0/0 73 [58-102] | 0/15 56 [33-91] | 0/28 32 [12-61] | 0/68 11 [11-16] | 2/93 11 [10-11] | 2/98 10 [9-11] | 3/97 9 [8-10] |

**horizon 24 months, max_open 2**

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 75 [65-87] | 0/0 74 [56-94] | 0/12 62 [40-89] | 0/38 32 [12-69] | 2/67 11 [10-22] | 2/94 11 [10-11] | 4/96 9 [7-10] |
| E / 10p | 0/0 64 [57-77] | 0/2 44 [35-64] | 0/58 12 [12-22] | 0/94 11 [11-12] | 0/96 11 [10-11] | 2/96 11 [10-11] | 2/98 10 [7-11] |
| B / 4p | 0/0 100 [71-140] | 0/0 115 [62-205] | 0/2 104 [45-220] | 2/21 77 [27-194] | 2/38 37 [12-110] | 2/81 11 [10-12] | 2/94 10 [9-11] |
| B / 10p | 0/0 101 [71-129] | 0/0 103 [52-156] | 0/44 69 [11-125] | 0/67 12 [11-41] | 2/92 11 [11-12] | 2/98 11 [10-11] | 2/98 10 [9-11] |
| A / 4p | 0/0 106 [57-131] | 0/10 99 [35-145] | 0/40 51 [12-106] | 2/71 12 [11-33] | 2/92 11 [10-11] | 2/98 11 [9-11] | 2/98 9 [5-10] |
| A / 10p | 0/0 91 [45-119] | 0/44 42 [12-110] | 0/52 12 [11-58] | 2/77 11 [11-12] | 4/96 11 [10-11] | 2/98 10 [9-11] | 6/94 9 [6-10] |

**horizon 24 months, max_open 3**

| var / universe | f=5% | f=10% | f=15% | f=20% | f=25% | f=30% | f=40% |
|---|---|---|---|---|---|---|---|
| E / 4p | 0/0 80 [62-92] | 0/0 79 [50-102] | 0/15 60 [34-89] | 0/38 32 [12-66] | 0/69 11 [11-25] | 2/94 10 [9-11] | 8/92 9 [7-11] |
| E / 10p | 0/0 75 [64-97] | 0/0 59 [43-94] | 0/42 25 [12-55] | 0/92 11 [10-12] | 0/100 10 [10-11] | 2/98 10 [9-11] | 2/98 9 [7-10] |
| B / 4p | 0/0 95 [64-140] | 0/0 106 [49-201] | 0/12 91 [31-202] | 2/29 61 [12-144] | 2/58 12 [10-78] | 0/92 11 [10-12] | 0/98 10 [8-10] |
| B / 10p | 0/0 117 [93-161] | 0/10 114 [78-204] | 8/52 12 [12-134] | 15/79 12 [11-12] | 15/85 11 [10-12] | 10/90 10 [10-12] | 4/96 9 [8-10] |
| A / 4p | 0/0 77 [46-97] | 0/31 49 [12-81] | 0/62 12 [11-38] | 2/96 11 [11-11] | 2/98 10 [10-11] | 2/98 11 [9-11] | 2/98 9 [8-10] |
| A / 10p | 0/0 95 [61-128] | 0/46 20 [12-91] | 0/58 12 [11-31] | 0/96 11 [11-12] | 2/98 11 [10-11] | 2/98 10 [9-11] | 4/96 9 [8-11] |

## T4. Small-account realism: E, 10 pairs, max_open 2, BTC trade skipped when f*equity/(stop distance in price) < 0.002 BTC

| pool | H | f | P(goal) base | P(ruin) base | P(goal) min-qty | P(ruin) min-qty | median base | median min-qty | BTC trades skipped / path (avg) |
|---|---|---|---|---|---|---|---|---|---|
| all 2021-01..2026-11 | 12 | 15% | 2 | 14 | 2 | 12 | 60 | 61 | 3.8 |
| all 2021-01..2026-11 | 24 | 15% | 9 | 31 | 9 | 28 | 53 | 56 | 6.6 |
| all 2021-01..2026-11 | 12 | 20% | 5 | 31 | 5 | 30 | 40 | 42 | 2.4 |
| all 2021-01..2026-11 | 24 | 20% | 13 | 53 | 13 | 52 | 12 | 12 | 3.7 |
| 2023-01..2026-11 | 12 | 15% | 1 | 20 | 1 | 14 | 42 | 47 | 4.5 |
| 2023-01..2026-11 | 24 | 15% | 4 | 46 | 4 | 37 | 19 | 31 | 8.2 |
| 2023-01..2026-11 | 12 | 20% | 2 | 43 | 2 | 37 | 22 | 27 | 2.9 |
| 2023-01..2026-11 | 24 | 20% | 5 | 70 | 6 | 64 | 11 | 12 | 4.6 |

BTC share of E/10p trades: 92/1164; BTC stop distance in price: median 3729 USDT (range 806-6779); min equity for 0.002 BTC at f=15%: median 50 USDT, at f=20%: 37 USDT.

## T3c. Sensitivity: live margin cap (notional <= 0.95 x 30 x equity / max_open) applied per trade, E, f large; 24m, pool all

| univ | max_open | f | P(goal) no cap | P(ruin) no cap | P(goal) capped | P(ruin) capped |
|---|---|---|---|---|---|---|
| 4 | 2 | 30% | 14 | 63 | 14 | 63 |
| 4 | 2 | 40% | 14 | 81 | 14 | 81 |
| 4 | 3 | 30% | 15 | 69 | 15 | 69 |
| 4 | 3 | 40% | 14 | 84 | 14 | 84 |
| 10 | 2 | 30% | 13 | 81 | 13 | 81 |
| 10 | 2 | 40% | 11 | 89 | 11 | 89 |
| 10 | 3 | 30% | 12 | 85 | 12 | 85 |
| 10 | 3 | 40% | 11 | 89 | 11 | 89 |

## T5. Best f for P(goal in 24 months) and P(goal)/P(ruin) at f=10/15/20 (bootstrap; max_open 2; both pools)

| pool | var | universe | best f | P(goal)/P(ruin) at best f | f=10 | f=15 | f=20 |
|---|---|---|---|---|---|---|---|
| all 2021-01..2026-11 | E | 10p | 25% | 14/71 | 3/8 | 9/31 | 13/53 |
| all 2021-01..2026-11 | B | 10p | 20% | 21/41 | 9/4 | 19/20 | 21/41 |
| all 2021-01..2026-11 | A | 10p | 15% | 15/60 | 11/28 | 15/60 | 14/77 |
| all 2021-01..2026-11 | E | 4p | 40% | 14/81 | 1/2 | 5/14 | 9/31 |
| all 2021-01..2026-11 | B | 4p | 30% | 25/49 | 5/1 | 15/8 | 22/20 |
| all 2021-01..2026-11 | A | 4p | 20% | 22/58 | 13/15 | 20/39 | 22/58 |
| 2023-01..2026-11 | E | 10p | 25% | 6/85 | 1/16 | 4/46 | 5/70 |
| 2023-01..2026-11 | B | 10p | 20% | 17/51 | 7/7 | 15/29 | 17/51 |
| 2023-01..2026-11 | A | 10p | 15% | 14/61 | 11/29 | 14/61 | 14/78 |
| 2023-01..2026-11 | E | 4p | 40% | 13/80 | 1/1 | 4/11 | 8/27 |
| 2023-01..2026-11 | B | 4p | 25% | 30/27 | 6/0 | 18/5 | 27/15 |
| 2023-01..2026-11 | A | 4p | 20% | 25/50 | 14/9 | 22/29 | 25/50 |

Same, max_open 3:

| pool | var | universe | best f | P(goal)/P(ruin) at best f | f=10 | f=15 | f=20 |
|---|---|---|---|---|---|---|---|
| all 2021-01..2026-11 | E | 10p | 20% | 15/62 | 5/12 | 12/41 | 15/62 |
| all 2021-01..2026-11 | B | 10p | 20% | 19/56 | 10/9 | 18/33 | 19/56 |
| all 2021-01..2026-11 | A | 10p | 15% | 17/66 | 16/36 | 17/66 | 15/81 |
| all 2021-01..2026-11 | E | 4p | 30% | 15/68 | 1/2 | 7/17 | 11/36 |
| all 2021-01..2026-11 | B | 4p | 25% | 23/47 | 7/2 | 16/14 | 22/30 |
| all 2021-01..2026-11 | A | 4p | 20% | 18/71 | 12/28 | 18/53 | 18/71 |
| 2023-01..2026-11 | E | 10p | 25% | 13/81 | 4/15 | 10/44 | 12/66 |
| 2023-01..2026-11 | B | 10p | 15% | 22/34 | 14/10 | 22/34 | 22/57 |
| 2023-01..2026-11 | A | 10p | 15% | 18/69 | 17/38 | 18/69 | 14/83 |
| 2023-01..2026-11 | E | 4p | 30% | 15/65 | 1/2 | 6/13 | 11/31 |
| 2023-01..2026-11 | B | 4p | 25% | 32/37 | 11/1 | 23/8 | 31/21 |
| 2023-01..2026-11 | A | 4p | 20% | 20/65 | 13/19 | 19/46 | 20/65 |

Rolling starts, max_open 2, 24 months:

| var | universe | best f | P(goal)/P(ruin) at best f | f=10 | f=15 | f=20 |
|---|---|---|---|---|---|---|
| E | 10p | 30% | 2/96 | 0/2 | 0/58 | 0/94 |
| B | 10p | 25% | 2/92 | 0/0 | 0/44 | 0/67 |
| A | 10p | 40% | 6/94 | 0/44 | 0/52 | 2/77 |
| E | 4p | 40% | 4/96 | 0/0 | 0/12 | 0/38 |
| B | 4p | 20% | 2/21 | 0/0 | 0/2 | 2/21 |
| A | 4p | 20% | 2/71 | 0/10 | 0/40 | 2/71 |

### T4 reading

BTC is only 92 of 1164 E trades and has negative expectancy in E (avg R -0.022, PF 0.92), so skipping BTC trades because of the 0.002 BTC minimum does not hurt; it helps a little (P(ruin) 53 % -> 52 % at f=20 24m all-pool; 46 % -> 37 % at f=15 24m in the 2023+ pool; P(goal) unchanged within 1 point). The minimum binds at the start: with 65 USDC, f=15 % blocks 17 % of the BTC trades (31 % for 2025-26 prices), f=20 % blocks 1 % (3 %). BTC stop distance in price: median 3729 USDT over the sample, 4230 USDT for 2025-26 (median entry 88k), so 0.002 BTC needs equity of about 50 USDT at f=15 % and 37 at f=20 %. Not modelled: minimum notional/lot size on the other nine pairs (assumed non-binding at these sizes, not checked), leverage margin cap (T3c: no effect).

## 5. What differs from the Python study's conclusions

| claim in the Python study | lab (this study) |
|---|---|
| A avg R +0.23 vs E +0.07 (4 pairs) | A +0.135, E +0.060, B +0.162 (4p); A-E CI [-0.053, +0.214] includes 0; B-E [+0.021, +0.199] does not |
| E on 10 pairs best P(goal) 33 % at f=20 with 41 % ruin | E 10p: 13 % goal / 53 % ruin at f=20 (all months), best 14 % at f=25; 5 % / 70 % in the 2023+ pool |
| f=15: 30 % / 19 % (E 10p) | 9 % / 31 % (all), 4 % / 46 % (2023+) |
| E on 4 pairs 13 % | 9 % at f=20 (31 % ruin); best 14 % at f=40 (81 % ruin) |
| f=40: 10-18 % goal, 82-89 % ruin | E 4p 14 %/81 %, E 10p 10 %/89 %: same range |
| 10 pairs beat 4 pairs for E (33 % vs 13 % at f=20) | not in the lab: at the same f, 10p has somewhat more goal but about double the ruin (f=20: 13/53 vs 9/31); at the same ruin they are equal (E 10p f=15 9/31 = E 4p f=20 9/31); in the 2023+ pool 4p is clearly better (f=20: 8/27 vs 5/70). Per symbol E avg R: LTC -0.10, LINK -0.03, AVAX -0.02, BTC -0.02 (negative), BNB +0.17, DOGE +0.14 |
| keep half / E is the live setting | in the lab B (no keep) is the best of E/B/A on 4 pairs and 10 pairs for P(goal) at equal ruin: 10p f=20 B 21/41 vs E 13/53 (all months); 4p f=20 B 22/20 vs E 9/31 |
| "E removes the fat right tail" | confirmed: p90 R +0.61 (E 4p) vs +1.84 (A 4p); median R +0.15 vs -0.27 |

## 6. Weaknesses, not run, possible lab-vs-live differences

* Sample size: E 4p 426 trades, 10p 1164; avg-R CIs include 0 for E on both universes; variant differences (A-E, B-E) are borderline. Per-symbol cells are 86-149 trades; period cells for 4 pairs 97-172. The 2020-22 period is mostly 4-8 pairs (SOL/AVAX/DOGE history starts 2020-09/2021).
* P(goal) is dominated by rare long right tails (A, B) or by streaks of small winners (E); bootstrap months are independent resamples, which destroys serial regime structure; the rolling-start results (real order, 48 overlapping starts, effectively 2-3 independent 24-month periods) are much lower and should be read as the pessimistic bound.
* Lab at 30x does not trade at all (liquidation rule); I used 2x with BE/ROI conversion. The live cross-margin and the margin cap are not replicated; if the live bot at 30x really refuses entries whose stop is beyond cross-liq at the chosen risk, results at high f (>= 40 %) would differ. Not verified against live logs.
* Execution realism: entry at the signal bar close vs live market order a few minutes later; stop-first rule inside 4h bars; keep/BE use bar extremes (intrabar) where live uses 5-min marks; trail ATR fixed at entry vs live current ATR with 0.1 ATR steps; 1h gate checked once; funding after 2026-11 estimated; exchange minimum sizes only modelled for BTC (T4).
* Gap handling: 25 days at the very start of 2020-12 and the two junction gaps filled with separate short runs (fill trades: E 9, B 8, A 13); the months 2022-12/2023-01 and 2024-12/2025-01 are therefore built from two runs.
* Not run: other leverage with ROI-matched BE besides 1-5 (checked only window 0 for 1/2/3/5/30); other strategies; Python trades were not re-run, only read from the pickles (same variant letters; Python B has no lab equivalent). The lab's other strategies' rows (trend_pullback, mean_reversion) were ignored.
* `LAB_NO_SIGNAL_EXIT` ablation covers E and A only, main windows only.
