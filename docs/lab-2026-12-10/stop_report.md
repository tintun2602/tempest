# Tighter initial stop for Tempest: lab study (branch `lab-trades`, 2026-12-14)

## Summary (numbers from the scripts; no recommendation beyond the tables)

1. **Setup.** 7 pairs, the pyramid study's windows, live exit rules at LEVERAGE 2. BASE reproduces: 666 trades, +91.6 R, avg +0.137, PF 1.68. With `LAB_STOP_ATR` unset or 1.5 all five window files are identical to the old ones (n and sum of ret, section 0). R = units of the first fill's risk at the initial stop.
2. **What holds: the edge per unit of risk survives a tighter stop.** No pyramid, avg R +0.137 (k=1.5) / +0.208 (1.0) / +0.239 (0.5) / +0.335 (0.25), PF 1.68 / 1.73 / 1.48 / 1.48; total R minus BASE at k=1.0 +49.0 [+16.9, +82.5], at k=0.5 +90.5 [-7.9, +194.9]. The price is more stops: win rate 66 / 63 / 48 / 35 %, share of trades ending at the initial stop 8 / 22 / 45 / 62 %, longest losing streak 9 / 9 / 11 / 14.
3. **What does not hold: the account.** Pool all, f=0.30, 3 slots, capm 9.5, P(goal)/P(ruin) at 24 m: k=2.0 40/45, 1.5 37/57, 1.25 31/67, 1.0 29/70, 0.75 21/79, 0.5 11/89, 0.25 11/89. At f=0.20: 2.0 39/18, 1.5 46/30, 1.0 47/44, 0.75 36/60. Same order in the 2023+ pool (f=0.30: 1.5 41/54, 1.0 30/70). Double bootstrap, k=1.0 minus k=1.5 at f=0.30 (all months): goal -6.6 [-16.4, +1.2] pts, ruin +11.0 [+1.4, +22.3] pts.
4. **A tighter stop buys size only up to the cap.** Median first position at f=0.30 (account multiple): 2.5x (k=2.0), 3.3x (1.5), 4.0x (1.25), 5.0x (1.0), 6.6x (0.75), 9.5x (0.5), 9.5x (0.33); C = 9.5, so below k about 0.5 the median position sits at the cap and the tighter stop only adds stops. With capm 15.8 (50x) the ranking is unchanged (T2).
5. **Live reference** (k=1.5, N=3, X=10, f=0.30, with caps): 12 m 38/50, 24 m 44/55 (median end equity 12); the pyramid study's own run of this configuration without caps gives 37/51 at 12 m and 43/56 at 24 m in the pyramid study's own tables, reproduced here from its trade lists (T2 reference rows); the live reference differs by 1 point (X=10 cut and caps: 784 against 793 trades). I could NOT reproduce the brief's 12-month ruin of 56-59 %: the configuration gives 38/50 at 12 m and 44/55 at 24 m (the brief's ruin range matches the 24-month figure). X=20 instead of 10 changes nothing material at k >= 0.75 (43/56 against 44/55 at k=1.5).
6. **Best rows of the grid by P(goal)/P(ruin), pool all:** B k=1.5, f=0.20, X=10: 12 m 37/28 (median 164), 24 m 56/35 (median 405); A k=1.5, f=0.20: 24 m 46/30 (median 255); A k=1.0, f=0.20: 24 m 47/44 (median 95); A k=2.0, f=0.20: 24 m 39/18 (median 288). Tighter stops with the pyramid at f=0.30: k=1.0 25/72 / 26/74, k=0.75 18/81 / 18/82, k=0.5 6/94 / 6/94 (12 m / 24 m); double bootstrap B k=1.0 minus B k=1.5 at f=0.30: goal -16.3 [-29.7, -3.0] pts.
7. **Slippage stress (T3a).** Extra 0.25 % of price on every stop exit: live reference 24 m 44/55 to 30/69; B k=1.0 f=0.30 26/74 to 17/83; avg R of A k=0.25 +0.335 to +0.167, of A k=1.5 +0.137 to +0.115. The tighter the stop the more the extra slippage costs.
8. **Stop timing (T3b).** Managing stops, break-even/keep/trail and adds on 1h candles instead of 4h bars: A k=1.5 total R +82.8 against +91.6 (24 m 37/59 against 37/57); live reference total R +113.3 against +158.1, 24 m 34/65 against 44/55. The pyramid's result is the part that depends on timing; the initial stop itself acts from the next candle in both modes. 5-minute polling is NOT tested (no 5m data in the lab).
9. **Caveats.** k and f are picked from a grid on the same history (8 k x 3 f x 2 X x 2 pools, in-sample); the caps are per slot only (no shared margin, other slots' P&L ignored; X uses the position's own unrealised gain); the lab runs at LEVERAGE 2 (no 30x liquidation or funding on the bigger notional), fills stops at the stop price on 4h/1h bars, costs 5 bps fee + 5 bps slippage per fill; the rolling real-order starts (48 / 60 starts) disagree with the bootstrap in places and do not discriminate; the double bootstrap intervals are wide (+/-10 points and more).

---

## 0. What was run and what was verified

* **Lab flags (this study, lab only, branch `lab-trades`):** `LAB_STOP_ATR=<k>` (initial stop of the breakout long and short = k x trend ATR, unset = 1.5); `LAB_PYRAMID_MAXX=f:X:C` (first fill m1 = min(f / stop_pct, C) x account, an add cut so the whole position stays at or below X x equity, equity = 1 + the position's unrealised gain at the add price, an add under 10 % of a part skipped and its step used up, counted in `refused`; the liquidation check `LAB_PYRAMID_LIQ` then uses the same capped scale); `LAB_TRADES_HELD=1` (extra CSV column `held` = notional still open at the exit, used for T3a); `LAB_STOP_HOURLY=1` (T3b).
* **Runs:** A = no pyramid, k in {2.0, 1.5, 1.25, 1.0, 0.75, 0.5, 0.33, 0.25} at RISK 1 %. B = N=3, step 0.5 ATR, stop rule S1, keep 0.5, `LAB_PYRAMID_LIQ=f:3` (the setting of the pyramid study's live-equivalent runs), `LAB_PYRAMID_MAXX=f:X:9.5`, k in {1.5, 1.0, 0.75, 0.5, 0.33}, f in {0.30, 0.20}, X in {10, 20}. Each variant on the five windows (`LAB_END_DAYS_AGO` 4 / 734 / 1464 with 730 days, 704 / 1434 with 100 days; UTC date 2026-12-14 throughout, so no shift). Hourly management: the same variants with `LAB_STOP_HOURLY=1`. Trade lists in `SIM/sout/`.
* **Identity check (flag unset and `LAB_STOP_ATR=1.5` against the old `pout` lists; the new binary also writes a `refused` column, so the old column set is compared; pyramid replicas also compare the `_adds.csv` files):**

| run | against | trades per window (4 / 734 / 1464 / 704 / 1434) | sum of ret per window | identical |
|---|---|---|---|---|
| S_BASE0 | pout/BASE | 1086 / 1085 / 1143 / 173 / 140 | 0.145585 / -0.069872 / -0.167755 / -0.061648 / -0.262240 | yes |
| S_A_k1.5 | pout/BASE | 1086 / 1085 / 1143 / 173 / 140 | 0.145585 / -0.069872 / -0.167755 / -0.061648 / -0.262240 | yes |
| S_R_P3S1 | pout/P3_0.5_S1 | 1177 / 1165 / 1215 / 189 / 152 | 0.056912 / -0.267024 / -0.048686 / -0.030833 / -0.095544 | yes |
| S_R_P3S1_k15 | pout/P3_0.5_S1 | 1177 / 1165 / 1215 / 189 / 152 | 0.056912 / -0.267024 / -0.048686 / -0.030833 / -0.095544 | yes |
| S_R_P3S0 | pout/P3_0.5_S0 | 1117 / 1115 / 1190 / 183 / 145 | 0.098500 / -0.254527 / -0.131484 / -0.063767 / -0.130311 | yes |
| S_R_P3S1_liq30 | pout/KS_A30_P3_0.5 | 1174 / 1164 / 1215 / 189 / 150 | 0.072429 / -0.130819 / -0.054292 / -0.031588 / -0.083766 | yes |

* **Loader check:** the 7-pair, windowed BASE0 gives 666 trades, total R +91.55, avg +0.1375, PF 1.679. The filler windows are cut with the reference instant of the pyramid study (birth time of `pout/BASE_e4_d730.csv`, fixed in `sload.py`).
* **Cap check** (RISK 1 %, LEVERAGE 2: the lab caps the risk-sized notional at 0.95 x 2 = 1.9 x equity): no trade in any variant has `0.01 / stop_pct` above 1.9 (largest 1.877 at k=0.25, A), so no variant needed the RISK 0.25 % rerun. Table at the end of T1.
* **Tests and lint (worktree, Rust 1.85):** `cargo +1.85 test --release`: 353 passed, 0 failed, 1 ignored (as before). `cargo +1.85 clippy --all-targets`: 3 warnings (2 x unknown lint `clippy::manual_is_multiple_of`, 1 x unnecessary map on constructor `Some(_)` in `open_position`), the same three as before, none new.
* **Not verified:** the live bot's own behaviour with these settings (nothing was run against the exchange); 5-minute stop timing; the margin cap across slots; funding and liquidation at 30x on the larger positions; any k below 0.25 or between the grid points; other pairs.

## 1. Code reading: where the initial stop distance enters (`labwt`, branch `lab-trades`; line numbers of the committed files)

* **The flag.** `src/strategies.rs:63` `breakout_stop_atr()` reads `LAB_STOP_ATR` (positive finite number, else `STOP_ATR` = 1.5, :59). Long: `breakout()` passes it to `buy_with_atr_stop` (:220, stop = price - stop_atr x ATR at :274). Short: `breakout_short()` (:159) to `short_with_atr_stop` (:184). Mean reversion and the pullback strategy keep 1.5 / their own stops. The stop is measured from the signal bar's close, the fill is the close with 5 bps slippage, so `stop_pct` is a little larger than k x ATR / price.
* **Sizing.** `lab.rs:813` `stop_pct = risk / entry_price`; `:836` `notional = min(risk_per_trade / stop_pct, 0.95 x leverage)`. At small k the first term grows as 1/k; the cap (1.9 x equity at RISK 1 %, LEVERAGE 2) binds when stop_pct < 0.526 %, which never happens in these runs (smallest stop 0.533 % at k=0.25, cap check above). With a pyramid the capped notional is divided by N (`start_pyramid` :862), so the same condition applies. In the account simulation the cap C (9.5 x, live per-slot margin cap) is applied in `simlib54.simpath` as `min(f, capm x stop_pct)`; in B runs also in the lab through `pyramid_maxx` (:924) and `add_to_winner` (:991, uses the trade's own initial-stop distance).
* **Liquidation.** `lab.rs:817-822` refuses an entry whose stop is beyond the isolated liquidation price (`Venue::liquidation_price` :138, 1 / leverage - 0.5 % from the entry). At LEVERAGE 2 that is 49.5 % away, so it cannot bind at any k; the live bot's lone cross-margin check (`plan_entry`, `liquidation_price`) is not in the lab for entries. For adds the lab has the optional `LAB_PYRAMID_LIQ` check (:1040), which depends on the position size, hence indirectly on the stop distance through m1; `refused` in the B trade lists counts both its refusals and the adds skipped by the X cut: 0-15 steps per variant (largest: k=0.33, X=20, f=0.30, 15 steps against 455 adds filled).
* **The 2R target.** `:824` `target = entry +/- REWARD_RISK x risk` scales with k. It is inert here: with `TRAILING_STOP_ATR` set the exit test ignores the target (`exit_on_bar` :1082, `!trailing`), and `take_partial` (:1286) needs `PARTIAL_TP_PCT`, which these runs do not set.
* **The trail "never looser than the initial stop".** `effective_stop` :1166-1186: `stop = max(pos.stop, extreme - 2 ATR)` (long). `pos.stop` starts at the initial stop and is raised by break-even and the ladder. At k < 2 the initial stop is tighter than the 2-ATR trail until the best price has moved (2 - k) ATR, so the initial stop protects the trade early unless break-even (+2.5 %) or the keep rule has raised the stop first: the trail takes over at +1.0 ATR for k=1.0, +1.5 ATR for k=0.5. At k=2.0 the trail is at least as tight from the first bar (T1: 0 % of trades end at the initial stop). At k > 2 the trail would be tighter than the initial stop right away.
* **Rules that do NOT depend on k.** Break-even (`breakeven_reached`, strategy.rs:142, applied lab.rs:584): +2.5 % in price (5 % ROI at LEVERAGE 2). The trigger lies further from the entry than the median initial stop at k <= 0.33 (median stop 2.0 % and 1.5 %) and about level with it at k=0.5 (3.0 %), so there the stop is hit before break-even can act. Keep 15 % from +2.5 % (`keep_share` :1192), the daily-RSI lock (:1228), the 10-bar signal exit, the 1h gate and the pyramid add levels (first fill + step x ATR at entry, :963) are defined independently of the stop distance. Funding and fees scale with the notional, which is larger at small k.
* **Liquidation of the live position at 30x** does not look like a limit on k in the live entry guard (arithmetic, not a lab run): an uncapped position sized at entry risk f has its lone cross-margin liquidation about stop distance / f - 0.5 % from the entry (3.3 x the stop distance at f=0.30); a position at the 9.5x cap has it about 1 / 9.5 - 0.5 % = 10 % away, and only stops of 3.2 % or less (f / 9.5) are capped. So `plan_entry`'s liquidation check should not refuse an entry at any k in the grid.

## T1a. Trade statistics per variant (7 pairs, 4h / 96 bars / 1h gate on, live exit rules at LEVERAGE 2, 2020-12..2026-12 windows as in the pyramid study)

R = result in units of the FIRST fill's risk at the initial stop (= the entry risk f; ret / (0.01 / N), N = 1 without pyramid, 3 with). A variants: no pyramid. B variants: N=3, step 0.5 ATR, stop rule S1, keep 0.5, liquidation check `f:3`, `LAB_PYRAMID_MAXX=f:X:9.5`. "at initial stop" = share of trades whose exit is a stop fill at or beyond the initial stop price (stops that were moved up first are not counted).

| variant | n | >=1 add | all adds | win % | avg R | median R | PF | total R | R/yr | worst | p1 | p5 | max loss streak | at initial stop | median hold h |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| BASE (k=1.5, no pyramid) | 666 | 0 % | 0 % | 66.1 | +0.137 | +0.04 | 1.68 | +91.6 | +15.3 | -1.1 | -1.04 | -1.02 | 9 | 8 % | 32 |
| A_k2.0 | 664 | 0 % | 0 % | 66.3 | +0.101 | +0.03 | 1.65 | +67.0 | +11.2 | -1.0 | -0.94 | -0.79 | 8 | 0 % | 32 |
| A_k1.5 | 666 | 0 % | 0 % | 66.1 | +0.137 | +0.04 | 1.68 | +91.6 | +15.3 | -1.1 | -1.04 | -1.02 | 9 | 8 % | 32 |
| A_k1.25 | 670 | 0 % | 0 % | 65.1 | +0.160 | +0.05 | 1.67 | +107.0 | +17.8 | -1.1 | -1.06 | -1.03 | 9 | 15 % | 28 |
| A_k1.0 | 676 | 0 % | 0 % | 63.0 | +0.208 | +0.06 | 1.73 | +140.6 | +23.4 | -1.1 | -1.06 | -1.04 | 9 | 22 % | 24 |
| A_k0.75 | 703 | 0 % | 0 % | 57.3 | +0.230 | +0.06 | 1.62 | +161.4 | +26.9 | -1.1 | -1.08 | -1.06 | 9 | 32 % | 20 |
| A_k0.5 | 761 | 0 % | 0 % | 47.7 | +0.239 | -0.16 | 1.48 | +182.0 | +30.3 | -1.2 | -1.13 | -1.09 | 11 | 45 % | 12 |
| A_k0.33 | 815 | 0 % | 0 % | 40.4 | +0.336 | -1.05 | 1.55 | +273.5 | +45.6 | -1.2 | -1.17 | -1.13 | 13 | 55 % | 8 |
| A_k0.25 | 869 | 0 % | 0 % | 34.8 | +0.335 | -1.08 | 1.48 | +291.2 | +48.5 | -1.3 | -1.23 | -1.17 | 14 | 62 % | 8 |
| B_k1.5_f0.30_X10 | 784 | 62 % | 20 % | 59.2 | +0.202 | +0.03 | 1.93 | +158.1 | +26.4 | -1.1 | -1.04 | -1.02 | 10 | 9 % | 20 |
| B_k1.5_f0.30_X20 | 793 | 62 % | 20 % | 58.4 | +0.196 | +0.03 | 1.90 | +155.7 | +26.0 | -1.1 | -1.04 | -1.02 | 10 | 9 % | 20 |
| B_k1.5_f0.20_X10 | 793 | 62 % | 20 % | 58.4 | +0.195 | +0.03 | 1.89 | +154.9 | +25.8 | -1.1 | -1.04 | -1.02 | 10 | 9 % | 20 |
| B_k1.5_f0.20_X20 | 793 | 62 % | 20 % | 58.4 | +0.196 | +0.03 | 1.90 | +155.7 | +26.0 | -1.1 | -1.04 | -1.02 | 10 | 9 % | 20 |
| B_k1.0_f0.30_X10 | 790 | 59 % | 19 % | 57.3 | +0.263 | +0.04 | 1.86 | +208.0 | +34.7 | -1.5 | -1.07 | -1.04 | 9 | 21 % | 16 |
| B_k1.0_f0.30_X20 | 803 | 59 % | 19 % | 55.3 | +0.279 | +0.04 | 1.89 | +223.9 | +37.3 | -1.5 | -1.07 | -1.04 | 9 | 21 % | 16 |
| B_k1.0_f0.20_X10 | 794 | 59 % | 19 % | 56.0 | +0.288 | +0.04 | 1.93 | +228.7 | +38.1 | -1.5 | -1.07 | -1.04 | 9 | 21 % | 16 |
| B_k1.0_f0.20_X20 | 803 | 59 % | 19 % | 55.3 | +0.279 | +0.04 | 1.90 | +224.3 | +37.4 | -1.5 | -1.07 | -1.04 | 9 | 21 % | 16 |
| B_k0.75_f0.30_X10 | 808 | 54 % | 18 % | 54.0 | +0.256 | +0.04 | 1.67 | +206.6 | +34.4 | -1.9 | -1.10 | -1.06 | 9 | 31 % | 16 |
| B_k0.75_f0.30_X20 | 831 | 54 % | 18 % | 51.4 | +0.302 | +0.03 | 1.76 | +251.0 | +41.8 | -2.0 | -1.10 | -1.06 | 9 | 31 % | 16 |
| B_k0.75_f0.20_X10 | 818 | 54 % | 18 % | 52.8 | +0.293 | +0.04 | 1.75 | +239.9 | +40.0 | -2.0 | -1.10 | -1.06 | 9 | 31 % | 16 |
| B_k0.75_f0.20_X20 | 831 | 54 % | 18 % | 51.4 | +0.302 | +0.03 | 1.76 | +251.1 | +41.9 | -2.0 | -1.10 | -1.06 | 9 | 31 % | 16 |
| B_k0.5_f0.30_X10 | 851 | 46 % | 16 % | 47.0 | +0.220 | -0.19 | 1.44 | +187.0 | +31.2 | -1.6 | -1.15 | -1.09 | 11 | 43 % | 12 |
| B_k0.5_f0.30_X20 | 877 | 46 % | 14 % | 43.2 | +0.276 | -0.42 | 1.52 | +242.3 | +40.4 | -2.5 | -1.59 | -1.10 | 11 | 43 % | 12 |
| B_k0.5_f0.20_X10 | 856 | 45 % | 15 % | 45.1 | +0.241 | -0.34 | 1.47 | +206.6 | +34.4 | -2.0 | -1.27 | -1.09 | 11 | 43 % | 12 |
| B_k0.5_f0.20_X20 | 877 | 46 % | 14 % | 43.2 | +0.276 | -0.42 | 1.52 | +241.8 | +40.3 | -2.5 | -1.59 | -1.10 | 11 | 43 % | 12 |
| B_k0.33_f0.30_X10 | 907 | 39 % | 14 % | 41.0 | +0.278 | -1.05 | 1.46 | +252.0 | +42.0 | -2.4 | -1.18 | -1.13 | 13 | 53 % | 8 |
| B_k0.33_f0.30_X20 | 925 | 38 % | 11 % | 36.8 | +0.399 | -1.05 | 1.61 | +369.5 | +61.6 | -3.0 | -2.02 | -1.15 | 22 | 53 % | 8 |
| B_k0.33_f0.20_X10 | 909 | 39 % | 14 % | 40.5 | +0.260 | -1.05 | 1.42 | +236.5 | +39.4 | -2.5 | -1.20 | -1.14 | 13 | 53 % | 8 |
| B_k0.33_f0.20_X20 | 930 | 38 % | 12 % | 36.8 | +0.368 | -1.05 | 1.56 | +342.6 | +57.1 | -3.0 | -2.01 | -1.15 | 22 | 53 % | 8 |

## T1b. Stop distance, first-position size, periods, sides, and total R minus BASE

Multiples are account multiples at the variant's entry risk f (A rows: f=0.30): first position = min(f / stop_pct, C) with C = 9.5 (0.95 x 30 / 3). "After adds" = the largest cost-basis notional the trade reached (m1 x parts held at the last add, adds that the X cut shortened counted by their size); it is measured at cost, while X limits the mark-to-market value including the gain, so values above X occur. total R minus BASE: month-block bootstrap 95 % interval (4000 resamples, * = interval excludes 0). R is in units of each variant's own risk at the stop and the position sizes differ, so these differences are in risk units, not in account terms (see T2).

| variant | f | median stop % | first position, median / p10 / p90 | after adds, median / p10 / p90 | avg R 2020-22 | 2023-24 | 2025-26 | avg R long | avg R short | n long / short | total R minus BASE [95 %] |
|---|---|---|---|---|---|---|---|---|---|---|---|
| BASE | 0.30 | 9.0 | 3.3 / 2.1 / 5.5 | 3.3 / 2.1 / 5.5 | +0.117 | +0.113 | +0.191 | +0.162 | +0.104 | 385 / 281 | - |
| A_k2.0 | 0.30 | 12.0 | 2.5 / 1.6 / 4.2 | 2.5 / 1.6 / 4.2 | +0.086 | +0.085 | +0.138 | +0.118 | +0.078 | 384 / 280 | -24.5 [-40.9, -9.2]* |
| A_k1.5 | 0.30 | 9.0 | 3.3 / 2.1 / 5.5 | 3.3 / 2.1 / 5.5 | +0.117 | +0.113 | +0.191 | +0.162 | +0.104 | 385 / 281 | +0.0 [+0.0, +0.0] |
| A_k1.25 | 0.30 | 7.5 | 4.0 / 2.5 / 6.6 | 4.0 / 2.5 / 6.6 | +0.139 | +0.109 | +0.244 | +0.181 | +0.130 | 389 / 281 | +15.5 [-0.8, +30.7] |
| A_k1.0 | 0.30 | 6.0 | 5.0 / 3.2 / 8.3 | 5.0 / 3.2 / 8.3 | +0.191 | +0.136 | +0.313 | +0.228 | +0.179 | 395 / 281 | +49.0 [+16.9, +82.5]* |
| A_k0.75 | 0.30 | 4.5 | 6.6 / 4.2 / 9.5 | 6.6 / 4.2 / 9.5 | +0.231 | +0.166 | +0.301 | +0.276 | +0.163 | 412 / 291 | +69.9 [+16.9, +128.9]* |
| A_k0.5 | 0.30 | 3.0 | 9.5 / 6.3 / 9.5 | 9.5 / 6.3 / 9.5 | +0.250 | +0.226 | +0.240 | +0.299 | +0.152 | 451 / 310 | +90.5 [-7.9, +194.9] |
| A_k0.33 | 0.30 | 2.0 | 9.5 / 9.5 / 9.5 | 9.5 / 9.5 / 9.5 | +0.362 | +0.390 | +0.244 | +0.424 | +0.205 | 486 / 329 | +181.9 [+31.0, +340.6]* |
| A_k0.25 | 0.30 | 1.5 | 9.5 / 9.5 / 9.5 | 9.5 / 9.5 / 9.5 | +0.353 | +0.304 | +0.347 | +0.375 | +0.272 | 529 / 340 | +199.6 [+2.8, +407.8]* |
| B_k1.5_f0.30_X10 | 0.30 | 8.9 | 3.4 / 2.1 / 5.6 | 5.8 / 2.4 / 11.0 | +0.222 | +0.209 | +0.168 | +0.292 | +0.072 | 463 / 321 | +66.6 [+18.0, +119.7]* |
| B_k1.5_f0.30_X20 | 0.30 | 8.8 | 3.4 / 2.1 / 5.7 | 5.9 / 2.4 / 12.2 | +0.222 | +0.171 | +0.195 | +0.274 | +0.083 | 472 / 321 | +64.2 [+12.2, +121.4]* |
| B_k1.5_f0.20_X10 | 0.20 | 8.8 | 2.3 / 1.4 / 3.8 | 3.9 / 1.6 / 8.1 | +0.222 | +0.169 | +0.193 | +0.272 | +0.082 | 472 / 321 | +63.3 [+11.8, +120.2]* |
| B_k1.5_f0.20_X20 | 0.20 | 8.8 | 2.3 / 1.4 / 3.8 | 3.9 / 1.6 / 8.1 | +0.222 | +0.171 | +0.195 | +0.274 | +0.083 | 472 / 321 | +64.2 [+12.2, +121.4]* |
| B_k1.0_f0.30_X10 | 0.30 | 5.9 | 5.1 / 3.2 / 8.3 | 8.4 / 3.6 / 13.3 | +0.336 | +0.164 | +0.287 | +0.343 | +0.146 | 471 / 319 | +116.5 [+41.5, +197.0]* |
| B_k1.0_f0.30_X20 | 0.30 | 5.9 | 5.1 / 3.2 / 8.4 | 8.4 / 3.6 / 18.0 | +0.346 | +0.166 | +0.329 | +0.371 | +0.141 | 482 / 321 | +132.3 [+39.3, +233.1]* |
| B_k1.0_f0.20_X10 | 0.20 | 5.9 | 3.4 / 2.1 / 5.5 | 5.6 / 2.4 / 10.9 | +0.347 | +0.221 | +0.292 | +0.399 | +0.124 | 473 / 321 | +137.1 [+53.7, +227.0]* |
| B_k1.0_f0.20_X20 | 0.20 | 5.9 | 3.4 / 2.1 / 5.6 | 5.6 / 2.4 / 12.0 | +0.346 | +0.166 | +0.330 | +0.371 | +0.141 | 482 / 321 | +132.7 [+39.5, +234.0]* |
| B_k0.75_f0.30_X10 | 0.30 | 4.5 | 6.6 / 4.2 / 9.5 | 9.5 / 4.7 / 14.3 | +0.394 | +0.154 | +0.199 | +0.398 | +0.048 | 480 / 328 | +115.1 [+18.2, +224.2]* |
| B_k0.75_f0.30_X20 | 0.30 | 4.4 | 6.8 / 4.2 / 9.5 | 9.5 / 4.7 / 19.5 | +0.429 | +0.195 | +0.271 | +0.460 | +0.064 | 500 / 331 | +159.4 [+32.4, +300.8]* |
| B_k0.75_f0.20_X10 | 0.20 | 4.5 | 4.5 / 2.8 / 7.3 | 6.9 / 3.1 / 12.6 | +0.427 | +0.220 | +0.210 | +0.458 | +0.050 | 487 / 331 | +148.4 [+40.7, +267.2]* |
| B_k0.75_f0.20_X20 | 0.20 | 4.4 | 4.5 / 2.8 / 7.4 | 7.0 / 3.2 / 15.7 | +0.429 | +0.196 | +0.271 | +0.460 | +0.064 | 500 / 331 | +159.6 [+32.4, +300.9]* |
| B_k0.5_f0.30_X10 | 0.30 | 3.0 | 9.5 / 6.3 / 9.5 | 9.5 / 7.0 / 14.8 | +0.266 | +0.205 | +0.177 | +0.338 | +0.042 | 511 / 340 | +95.4 [-25.4, +220.0] |
| B_k0.5_f0.30_X20 | 0.30 | 3.0 | 9.5 / 6.3 / 9.5 | 9.5 / 7.0 / 23.7 | +0.387 | +0.248 | +0.172 | +0.494 | -0.059 | 532 / 345 | +150.7 [-30.1, +344.3] |
| B_k0.5_f0.20_X10 | 0.20 | 3.0 | 6.6 / 4.2 / 9.5 | 9.2 / 4.6 / 13.4 | +0.337 | +0.196 | +0.171 | +0.389 | +0.017 | 516 / 340 | +115.1 [-22.3, +263.7] |
| B_k0.5_f0.20_X20 | 0.20 | 3.0 | 6.7 / 4.2 / 9.5 | 9.3 / 4.6 / 19.0 | +0.387 | +0.256 | +0.162 | +0.495 | -0.063 | 532 / 345 | +150.3 [-30.2, +344.3] |
| B_k0.33_f0.30_X10 | 0.30 | 2.0 | 9.5 / 9.5 / 9.5 | 9.5 / 9.5 / 14.7 | +0.423 | +0.237 | +0.146 | +0.424 | +0.049 | 553 / 354 | +160.4 [-13.3, +346.2] |
| B_k0.33_f0.30_X20 | 0.30 | 2.0 | 9.5 / 9.5 / 9.5 | 9.5 / 9.5 / 19.0 | +0.543 | +0.390 | +0.237 | +0.644 | +0.004 | 572 / 353 | +278.0 [+11.3, +572.5]* |
| B_k0.33_f0.20_X10 | 0.20 | 2.0 | 9.5 / 6.4 / 9.5 | 9.5 / 6.9 / 14.3 | +0.374 | +0.239 | +0.144 | +0.397 | +0.045 | 555 / 354 | +144.9 [-24.7, +316.7] |
| B_k0.33_f0.20_X20 | 0.20 | 2.0 | 9.5 / 6.4 / 9.5 | 9.5 / 6.9 / 19.0 | +0.450 | +0.393 | +0.241 | +0.606 | -0.016 | 575 / 355 | +251.1 [-9.2, +533.2] |

## Cap check (RISK 1 %, LEVERAGE 2: the lab caps the risk-sized notional at 0.95 x 2 = 1.9 x equity)

| variant | trades with 0.01 / stop_pct > 1.9 | largest 0.01 / stop_pct | smallest stop % |
|---|---|---|---|
| A_k2.0 | 0 | 0.256 | 3.912 |
| A_k1.5 | 0 | 0.339 | 2.947 |
| A_k1.25 | 0 | 0.406 | 2.464 |
| A_k1.0 | 0 | 0.505 | 1.981 |
| A_k0.75 | 0 | 0.667 | 1.498 |
| A_k0.5 | 0 | 0.985 | 1.016 |
| A_k0.33 | 0 | 1.455 | 0.687 |
| A_k0.25 | 0 | 1.877 | 0.533 |
| B_k1.5_f0.30_X10 | 0 | 0.339 | 2.947 |
| B_k1.5_f0.30_X20 | 0 | 0.339 | 2.947 |
| B_k1.5_f0.20_X10 | 0 | 0.339 | 2.947 |
| B_k1.5_f0.20_X20 | 0 | 0.339 | 2.947 |
| B_k1.0_f0.30_X10 | 0 | 0.505 | 1.981 |
| B_k1.0_f0.30_X20 | 0 | 0.505 | 1.981 |
| B_k1.0_f0.20_X10 | 0 | 0.505 | 1.981 |
| B_k1.0_f0.20_X20 | 0 | 0.505 | 1.981 |
| B_k0.75_f0.30_X10 | 0 | 0.667 | 1.498 |
| B_k0.75_f0.30_X20 | 0 | 0.667 | 1.498 |
| B_k0.75_f0.20_X10 | 0 | 0.667 | 1.498 |
| B_k0.75_f0.20_X20 | 0 | 0.667 | 1.498 |
| B_k0.5_f0.30_X10 | 0 | 0.985 | 1.016 |
| B_k0.5_f0.30_X20 | 0 | 0.985 | 1.016 |
| B_k0.5_f0.20_X10 | 0 | 0.985 | 1.016 |
| B_k0.5_f0.20_X20 | 0 | 0.985 | 1.016 |
| B_k0.33_f0.30_X10 | 0 | 1.455 | 0.687 |
| B_k0.33_f0.30_X20 | 0 | 1.455 | 0.687 |
| B_k0.33_f0.20_X10 | 0 | 1.455 | 0.687 |
| B_k0.33_f0.20_X20 | 0 | 1.455 | 0.687 |


## T2. Account level: start 54, goal 1000, ruin below 12, 3 slots, month-block bootstrap, 2000 paths (same draws for every row), 12 and 24 months

Cell = P(goal) % / P(ruin) %, median end equity (median of the paths without stopping at the goal). `capm` = cap on the first position as a multiple of the account: 9.5 = 0.95 x 30 / 3 (live), 15.8 = 0.95 x 50 / 3. The cap scales the whole trade, adds included, as in the pyramid study; the extra live limit on the total (X) is in the lab runs of the B rows. Pool "all" = months 2021-01..2026-11, "2023+" = 2023-01..2026-11. A rows: no pyramid, risk f at the initial stop. B rows: N=3 pyramid with the caps, run at the f shown.


### A variants (no pyramid), pool all, capm 9.5

| k | f=0.20, 12m | f=0.20, 24m | f=0.30, 12m | f=0.30, 24m | f=0.40, 12m | f=0.40, 24m |
|---|---|---|---|---|---|---|
| 2.0 | 13 / 10, 119 | 39 / 18, 288 | 22 / 34, 72 | 40 / 45, 47 | 23 / 58, 11 | 31 / 66, 11 |
| 1.5 | 22 / 21, 123 | 46 / 30, 255 | 27 / 47, 22 | 37 / 57, 12 | 25 / 68, 10 | 27 / 72, 9 |
| 1.25 | 25 / 30, 97 | 44 / 40, 137 | 25 / 59, 12 | 31 / 67, 11 | 22 / 75, 10 | 23 / 77, 9 |
| 1.0 | 30 / 34, 93 | 47 / 44, 95 | 26 / 65, 11 | 29 / 70, 11 | 20 / 78, 10 | 21 / 79, 10 |
| 0.75 | 26 / 51, 12 | 36 / 60, 12 | 20 / 77, 10 | 21 / 79, 10 | 15 / 84, 10 | 16 / 84, 10 |
| 0.5 | 16 / 77, 11 | 18 / 82, 11 | 11 / 88, 10 | 11 / 89, 10 | 9 / 91, 10 | 9 / 91, 10 |
| 0.33 | 14 / 82, 11 | 14 / 85, 11 | 11 / 87, 11 | 11 / 88, 11 | 11 / 87, 11 | 11 / 89, 11 |
| 0.25 | 11 / 86, 11 | 12 / 88, 11 | 11 / 86, 11 | 11 / 89, 11 | 10 / 87, 11 | 11 / 89, 11 |

### A variants (no pyramid), pool all, capm 15.8

| k | f=0.20, 12m | f=0.20, 24m | f=0.30, 12m | f=0.30, 24m | f=0.40, 12m | f=0.40, 24m |
|---|---|---|---|---|---|---|
| 2.0 | 13 / 10, 119 | 39 / 18, 288 | 22 / 34, 72 | 40 / 45, 47 | 23 / 58, 11 | 31 / 66, 11 |
| 1.5 | 22 / 21, 123 | 46 / 30, 255 | 27 / 47, 22 | 37 / 57, 12 | 25 / 68, 10 | 27 / 72, 9 |
| 1.25 | 25 / 30, 97 | 44 / 40, 137 | 26 / 59, 12 | 31 / 67, 11 | 22 / 75, 10 | 23 / 76, 9 |
| 1.0 | 30 / 34, 93 | 47 / 44, 95 | 26 / 65, 11 | 30 / 70, 11 | 21 / 78, 9 | 22 / 78, 9 |
| 0.75 | 26 / 51, 12 | 36 / 60, 12 | 21 / 77, 10 | 22 / 78, 10 | 16 / 83, 9 | 17 / 83, 9 |
| 0.5 | 16 / 78, 11 | 18 / 82, 11 | 11 / 88, 10 | 11 / 89, 10 | 9 / 90, 9 | 9 / 91, 9 |
| 0.33 | 12 / 86, 11 | 13 / 87, 11 | 8 / 91, 10 | 8 / 92, 10 | 7 / 93, 9 | 7 / 93, 9 |
| 0.25 | 10 / 90, 11 | 10 / 90, 11 | 8 / 92, 10 | 8 / 92, 10 | 7 / 92, 10 | 8 / 92, 10 |

### B variants (N=3 pyramid, S1, caps), pool all, capm 9.5

| k | f | X | 12m | 24m |
|---|---|---|---|---|
| 1.5 | 0.30 | 10 | 38 / 50, 12 | 44 / 55, 12 |
| 1.5 | 0.30 | 20 | 37 / 51, 12 | 43 / 56, 11 |
| 1.5 | 0.20 | 10 | 37 / 28, 164 | 56 / 35, 405 |
| 1.5 | 0.20 | 20 | 37 / 28, 163 | 56 / 35, 405 |
| 1.0 | 0.30 | 10 | 25 / 72, 11 | 26 / 74, 10 |
| 1.0 | 0.30 | 20 | 26 / 71, 11 | 27 / 73, 10 |
| 1.0 | 0.20 | 10 | 37 / 46, 38 | 46 / 51, 12 |
| 1.0 | 0.20 | 20 | 34 / 47, 25 | 44 / 53, 12 |
| 0.75 | 0.30 | 10 | 18 / 81, 10 | 18 / 82, 10 |
| 0.75 | 0.30 | 20 | 18 / 82, 10 | 18 / 82, 10 |
| 0.75 | 0.20 | 10 | 28 / 63, 11 | 32 / 67, 11 |
| 0.75 | 0.20 | 20 | 27 / 66, 11 | 30 / 70, 11 |
| 0.5 | 0.30 | 10 | 6 / 94, 10 | 6 / 94, 10 |
| 0.5 | 0.30 | 20 | 7 / 93, 10 | 7 / 93, 10 |
| 0.5 | 0.20 | 10 | 11 / 86, 11 | 12 / 88, 11 |
| 0.5 | 0.20 | 20 | 12 / 87, 11 | 12 / 88, 11 |
| 0.33 | 0.30 | 10 | 7 / 92, 11 | 7 / 93, 11 |
| 0.33 | 0.30 | 20 | 8 / 92, 11 | 8 / 92, 11 |
| 0.33 | 0.20 | 10 | 8 / 88, 11 | 9 / 91, 11 |
| 0.33 | 0.20 | 20 | 9 / 90, 11 | 9 / 91, 11 |

### A variants (no pyramid), pool 2023+, capm 9.5

| k | f=0.20, 12m | f=0.20, 24m | f=0.30, 12m | f=0.30, 24m | f=0.40, 12m | f=0.40, 24m |
|---|---|---|---|---|---|---|
| 2.0 | 14 / 11, 140 | 44 / 16, 369 | 24 / 32, 90 | 42 / 42, 78 | 25 / 59, 11 | 31 / 66, 10 |
| 1.5 | 25 / 19, 147 | 52 / 26, 373 | 30 / 46, 30 | 41 / 54, 12 | 27 / 66, 10 | 30 / 70, 9 |
| 1.25 | 27 / 29, 104 | 48 / 37, 151 | 27 / 58, 11 | 33 / 65, 11 | 24 / 72, 10 | 26 / 74, 9 |
| 1.0 | 30 / 34, 87 | 47 / 42, 87 | 26 / 65, 11 | 30 / 70, 11 | 21 / 76, 10 | 22 / 78, 10 |
| 0.75 | 25 / 54, 12 | 34 / 62, 11 | 19 / 77, 10 | 20 / 79, 10 | 15 / 84, 10 | 15 / 85, 10 |
| 0.5 | 20 / 74, 11 | 22 / 78, 11 | 15 / 83, 10 | 16 / 84, 10 | 12 / 86, 10 | 13 / 87, 10 |
| 0.33 | 14 / 81, 11 | 15 / 85, 11 | 13 / 84, 11 | 14 / 86, 11 | 13 / 84, 11 | 14 / 86, 11 |
| 0.25 | 11 / 85, 11 | 12 / 88, 11 | 11 / 85, 11 | 11 / 88, 11 | 11 / 85, 11 | 11 / 88, 11 |

### A variants (no pyramid), pool 2023+, capm 15.8

| k | f=0.20, 12m | f=0.20, 24m | f=0.30, 12m | f=0.30, 24m | f=0.40, 12m | f=0.40, 24m |
|---|---|---|---|---|---|---|
| 2.0 | 14 / 11, 140 | 44 / 16, 369 | 24 / 32, 90 | 42 / 42, 78 | 25 / 59, 11 | 31 / 66, 10 |
| 1.5 | 25 / 19, 147 | 52 / 26, 373 | 30 / 46, 30 | 41 / 54, 12 | 27 / 66, 10 | 30 / 70, 9 |
| 1.25 | 27 / 29, 104 | 48 / 37, 151 | 28 / 58, 11 | 33 / 65, 11 | 25 / 72, 9 | 26 / 74, 9 |
| 1.0 | 30 / 34, 87 | 47 / 42, 87 | 27 / 65, 11 | 30 / 70, 11 | 22 / 76, 9 | 23 / 77, 9 |
| 0.75 | 25 / 53, 12 | 34 / 62, 11 | 20 / 77, 10 | 21 / 79, 10 | 17 / 83, 9 | 17 / 83, 9 |
| 0.5 | 20 / 74, 11 | 22 / 78, 11 | 14 / 85, 10 | 14 / 86, 10 | 11 / 89, 9 | 11 / 89, 9 |
| 0.33 | 12 / 86, 11 | 13 / 87, 11 | 9 / 91, 10 | 9 / 91, 10 | 8 / 92, 9 | 8 / 92, 9 |
| 0.25 | 9 / 90, 11 | 9 / 91, 11 | 7 / 93, 10 | 7 / 93, 10 | 7 / 93, 10 | 7 / 93, 10 |

### B variants (N=3 pyramid, S1, caps), pool 2023+, capm 9.5

| k | f | X | 12m | 24m |
|---|---|---|---|---|
| 1.5 | 0.30 | 10 | 32 / 57, 12 | 37 / 62, 11 |
| 1.5 | 0.30 | 20 | 30 / 59, 12 | 35 / 64, 11 |
| 1.5 | 0.20 | 10 | 31 / 34, 100 | 48 / 43, 80 |
| 1.5 | 0.20 | 20 | 31 / 34, 94 | 48 / 43, 78 |
| 1.0 | 0.30 | 10 | 17 / 80, 11 | 17 / 83, 10 |
| 1.0 | 0.30 | 20 | 20 / 78, 11 | 21 / 79, 10 |
| 1.0 | 0.20 | 10 | 30 / 51, 12 | 39 / 58, 12 |
| 1.0 | 0.20 | 20 | 28 / 55, 12 | 35 / 62, 11 |
| 0.75 | 0.30 | 10 | 12 / 87, 10 | 12 / 88, 10 |
| 0.75 | 0.30 | 20 | 12 / 88, 10 | 12 / 88, 10 |
| 0.75 | 0.20 | 10 | 20 / 70, 11 | 23 / 76, 11 |
| 0.75 | 0.20 | 20 | 19 / 75, 11 | 21 / 79, 11 |
| 0.5 | 0.30 | 10 | 7 / 92, 10 | 7 / 93, 10 |
| 0.5 | 0.30 | 20 | 7 / 92, 10 | 7 / 93, 10 |
| 0.5 | 0.20 | 10 | 10 / 87, 11 | 10 / 90, 11 |
| 0.5 | 0.20 | 20 | 10 / 88, 11 | 10 / 90, 11 |
| 0.33 | 0.30 | 10 | 8 / 89, 11 | 9 / 91, 11 |
| 0.33 | 0.30 | 20 | 9 / 90, 11 | 9 / 91, 11 |
| 0.33 | 0.20 | 10 | 8 / 89, 11 | 8 / 92, 11 |
| 0.33 | 0.20 | 20 | 10 / 89, 11 | 10 / 90, 11 |

### Reference rows and check against the pyramid study (pool all, f=0.30, 3 slots)

| row | capm | 12m | 24m | note |
|---|---|---|---|---|
| live reference: k=1.5, N=3, X=10, f=0.30 (this study, caps) | 9.5 | 38 / 50, 12 | 44 / 55, 12 | lab flag MAXX 0.30:10:9.5 + LIQ 0.30:3 |
| same trades, no cap in the account sim | 0.0 | 38 / 50, 12 | 44 / 55, 12 |  |
| pyramid study P3_0.5_S1 as run (no caps, LIQ 0.30:3) loaded from pout/KS_A30_P3_0.5 | 0.0 | 37 / 51, 12 | 43 / 56, 11 | earlier study, same method |
| BASE (k=1.5, no pyramid), capm 9.5 | 9.5 | 27 / 47, 22 | 37 / 57, 12 |  |
| BASE, no cap | 0.0 | 27 / 47, 22 | 37 / 57, 12 | pyramid study: 27 / 47 at 12m, 37 / 57 at 24m |

### Rolling real-order starts (monthly starts 2021-01..2025-12 that end by 2026-12; 60 starts at 12 months, 48 at 24 months; P(goal) / P(ruin), %)

| variant | f | capm | 12m | 24m |
|---|---|---|---|---|
| A_k2.0 | 0.30 | 9.5 | 23 / 45 (n=60) | 25 / 58 (n=48) |
| A_k2.0 | 0.20 | 9.5 | 7 / 7 (n=60) | 19 / 8 (n=48) |
| A_k1.5 | 0.30 | 9.5 | 25 / 62 (n=60) | 25 / 75 (n=48) |
| A_k1.5 | 0.20 | 9.5 | 15 / 18 (n=60) | 31 / 33 (n=48) |
| A_k1.25 | 0.30 | 9.5 | 18 / 72 (n=60) | 12 / 85 (n=48) |
| A_k1.25 | 0.20 | 9.5 | 17 / 35 (n=60) | 19 / 56 (n=48) |
| A_k1.0 | 0.30 | 9.5 | 15 / 80 (n=60) | 10 / 90 (n=48) |
| A_k1.0 | 0.20 | 9.5 | 18 / 50 (n=60) | 15 / 69 (n=48) |
| A_k0.75 | 0.30 | 9.5 | 13 / 82 (n=60) | 12 / 88 (n=48) |
| A_k0.75 | 0.20 | 9.5 | 22 / 65 (n=60) | 21 / 79 (n=48) |
| A_k0.5 | 0.30 | 9.5 | 5 / 95 (n=60) | 6 / 94 (n=48) |
| A_k0.5 | 0.20 | 9.5 | 2 / 90 (n=60) | 2 / 98 (n=48) |
| A_k0.33 | 0.30 | 9.5 | 7 / 90 (n=60) | 8 / 92 (n=48) |
| A_k0.33 | 0.20 | 9.5 | 7 / 88 (n=60) | 8 / 92 (n=48) |
| A_k0.25 | 0.30 | 9.5 | 5 / 92 (n=60) | 6 / 94 (n=48) |
| A_k0.25 | 0.20 | 9.5 | 5 / 92 (n=60) | 6 / 94 (n=48) |
| B_k1.5_f0.30_X10 | 0.30 | 9.5 | 28 / 65 (n=60) | 25 / 75 (n=48) |
| B_k1.5_f0.20_X10 | 0.20 | 9.5 | 25 / 42 (n=60) | 38 / 54 (n=48) |
| B_k1.0_f0.30_X10 | 0.30 | 9.5 | 17 / 82 (n=60) | 10 / 90 (n=48) |
| B_k1.0_f0.20_X10 | 0.20 | 9.5 | 32 / 62 (n=60) | 25 / 75 (n=48) |
| B_k0.75_f0.30_X10 | 0.30 | 9.5 | 7 / 93 (n=60) | 8 / 92 (n=48) |
| B_k0.75_f0.20_X10 | 0.20 | 9.5 | 15 / 65 (n=60) | 21 / 79 (n=48) |
| B_k0.5_f0.30_X10 | 0.30 | 9.5 | 0 / 100 (n=60) | 0 / 100 (n=48) |
| B_k0.5_f0.20_X10 | 0.20 | 9.5 | 7 / 93 (n=60) | 8 / 92 (n=48) |
| B_k0.33_f0.30_X10 | 0.30 | 9.5 | 2 / 98 (n=60) | 2 / 98 (n=48) |
| B_k0.33_f0.20_X10 | 0.20 | 9.5 | 0 / 95 (n=60) | 0 / 100 (n=48) |


## Double bootstrap: how much of a 24-month difference between two rows at the same f is the finite history

Outer: 120 resamples of the calendar months of the pool (an alternative history); inner: 500 month-block paths on each, same draws for both rows, capm 9.5, 3 slots. Cell = median [2.5 %, 97.5 %] of (row minus reference) in percentage points, and the share of resamples where the row is ahead.

| pool | f | row | reference | difference in P(goal 24m) | ahead | difference in P(ruin 24m) |
|---|---|---|---|---|---|---|
| all | 0.30 | A_k1.25 | A_k1.5 | -4.8 [-13.3, +1.4] | 8 % | +8.3 [+1.4, +18.5] |
| all | 0.30 | A_k1.0 | A_k1.5 | -6.6 [-16.4, +1.2] | 8 % | +11.0 [+1.4, +22.3] |
| all | 0.30 | A_k0.75 | A_k1.5 | -15.7 [-28.6, -1.4] | 0 % | +20.8 [+5.2, +38.2] |
| all | 0.20 | A_k1.0 | A_k1.5 | +1.4 [-7.2, +8.8] | 61 % | +11.9 [+5.4, +22.4] |
| all | 0.20 | A_k0.75 | A_k1.5 | -9.7 [-21.6, +4.2] | 10 % | +29.0 [+17.0, +41.4] |
| all | 0.20 | A_k2.0 | A_k1.5 | -5.3 [-14.0, -0.2] | 2 % | -10.8 [-19.0, -4.8] |
| all | 0.30 | B_k1.0_f0.30_X10 | B_k1.5_f0.30_X10 | -16.3 [-29.7, -3.0] | 0 % | +17.8 [+3.8, +32.8] |
| all | 0.20 | B_k1.0_f0.20_X10 | B_k1.5_f0.20_X10 | -10.4 [-18.6, +3.6] | 9 % | +16.9 [+5.5, +30.4] |
| all | 0.20 | B_k0.75_f0.20_X10 | B_k1.5_f0.20_X10 | -23.8 [-39.0, -4.6] | 1 % | +32.2 [+15.4, +50.0] |
| all | 0.30 | B_k1.5_f0.30_X10 | A_k1.5 | +3.2 [-8.0, +15.2] | 68 % | +0.3 [-10.8, +12.2] |
| all | 0.20 | B_k1.5_f0.20_X10 | A_k1.5 | +8.0 [-10.2, +27.0] | 85 % | +4.2 [-10.2, +22.7] |
| 2023+ | 0.30 | A_k1.25 | A_k1.5 | -7.2 [-19.2, +1.0] | 6 % | +9.7 [+1.2, +25.5] |
| 2023+ | 0.30 | A_k1.0 | A_k1.5 | -10.8 [-27.8, -0.4] | 2 % | +14.8 [+3.0, +33.1] |
| 2023+ | 0.30 | A_k0.75 | A_k1.5 | -20.4 [-39.4, -1.8] | 0 % | +24.9 [+5.0, +43.7] |
| 2023+ | 0.20 | A_k1.0 | A_k1.5 | -4.0 [-17.2, +8.0] | 24 % | +13.9 [+6.0, +31.8] |
| 2023+ | 0.20 | A_k0.75 | A_k1.5 | -16.7 [-32.4, +1.4] | 5 % | +32.1 [+14.8, +55.4] |
| 2023+ | 0.20 | A_k2.0 | A_k1.5 | -5.1 [-16.7, +1.2] | 8 % | -7.5 [-16.0, -1.2] |
| 2023+ | 0.30 | B_k1.0_f0.30_X10 | B_k1.5_f0.30_X10 | -16.1 [-38.6, -2.6] | 0 % | +17.6 [+2.8, +40.4] |
| 2023+ | 0.20 | B_k1.0_f0.20_X10 | B_k1.5_f0.20_X10 | -9.3 [-25.4, +5.2] | 11 % | +14.6 [+3.4, +28.3] |
| 2023+ | 0.20 | B_k0.75_f0.20_X10 | B_k1.5_f0.20_X10 | -25.3 [-46.2, -3.6] | 1 % | +31.2 [+13.1, +55.0] |
| 2023+ | 0.30 | B_k1.5_f0.30_X10 | A_k1.5 | -5.2 [-20.8, +7.6] | 23 % | +8.7 [-4.6, +24.4] |
| 2023+ | 0.20 | B_k1.5_f0.20_X10 | A_k1.5 | -3.7 [-23.0, +17.2] | 36 % | +15.6 [-1.8, +35.4] |


## T3a. Extra slippage on stop exits (applied to every exit with reason "stop", to the notional still held at the exit, as a share of the exit price)

ΔR per trade = slip x held notional x (exit / entry) / (0.01 / N). Cells as in T2 (pool all, capm 9.5, f=0.30 for A and for B f=0.30 rows, f=0.20 for B f=0.20 rows).

| variant | f | slip | avg R | total R | PF | 12m | 24m |
|---|---|---|---|---|---|---|---|
| A_k2.0 | 0.30 | 0.00 % | +0.101 | +67.0 | 1.65 | 22 / 34, 72 | 40 / 45, 47 |
| A_k2.0 | 0.30 | 0.10 % | +0.095 | +62.9 | 1.61 | 20 / 36, 57 | 37 / 49, 13 |
| A_k2.0 | 0.30 | 0.25 % | +0.085 | +56.7 | 1.54 | 18 / 40, 42 | 32 / 54, 12 |
| A_k1.5 | 0.30 | 0.00 % | +0.137 | +91.6 | 1.68 | 27 / 47, 22 | 37 / 57, 12 |
| A_k1.5 | 0.30 | 0.10 % | +0.129 | +85.7 | 1.63 | 25 / 50, 12 | 34 / 60, 11 |
| A_k1.5 | 0.30 | 0.25 % | +0.115 | +76.9 | 1.56 | 22 / 55, 12 | 31 / 65, 11 |
| A_k1.25 | 0.30 | 0.00 % | +0.160 | +107.0 | 1.67 | 25 / 59, 12 | 31 / 67, 11 |
| A_k1.25 | 0.30 | 0.10 % | +0.148 | +99.4 | 1.61 | 23 / 63, 11 | 28 / 70, 11 |
| A_k1.25 | 0.30 | 0.25 % | +0.131 | +88.1 | 1.53 | 19 / 68, 11 | 24 / 75, 11 |
| A_k1.0 | 0.30 | 0.00 % | +0.208 | +140.6 | 1.73 | 26 / 65, 11 | 29 / 70, 11 |
| A_k1.0 | 0.30 | 0.10 % | +0.193 | +130.4 | 1.67 | 23 / 68, 11 | 26 / 73, 11 |
| A_k1.0 | 0.30 | 0.25 % | +0.170 | +115.1 | 1.57 | 20 / 74, 10 | 22 / 77, 10 |
| A_k0.75 | 0.30 | 0.00 % | +0.230 | +161.4 | 1.62 | 20 / 77, 10 | 21 / 79, 10 |
| A_k0.75 | 0.30 | 0.10 % | +0.208 | +146.5 | 1.55 | 17 / 80, 10 | 18 / 81, 10 |
| A_k0.75 | 0.30 | 0.25 % | +0.177 | +124.2 | 1.45 | 14 / 83, 10 | 15 / 85, 10 |
| A_k0.5 | 0.30 | 0.00 % | +0.239 | +182.0 | 1.48 | 11 / 88, 10 | 11 / 89, 10 |
| A_k0.5 | 0.30 | 0.10 % | +0.207 | +157.2 | 1.40 | 9 / 90, 10 | 9 / 91, 10 |
| A_k0.5 | 0.30 | 0.25 % | +0.158 | +120.0 | 1.29 | 6 / 93, 10 | 7 / 93, 10 |
| A_k0.33 | 0.30 | 0.00 % | +0.336 | +273.5 | 1.55 | 11 / 87, 11 | 11 / 88, 11 |
| A_k0.33 | 0.30 | 0.10 % | +0.285 | +232.2 | 1.44 | 8 / 90, 11 | 9 / 91, 11 |
| A_k0.33 | 0.30 | 0.25 % | +0.209 | +170.4 | 1.30 | 6 / 94, 11 | 6 / 94, 10 |
| A_k0.25 | 0.30 | 0.00 % | +0.335 | +291.2 | 1.48 | 11 / 86, 11 | 11 / 89, 11 |
| A_k0.25 | 0.30 | 0.10 % | +0.268 | +232.9 | 1.36 | 8 / 91, 11 | 8 / 92, 11 |
| A_k0.25 | 0.30 | 0.25 % | +0.167 | +145.4 | 1.21 | 5 / 94, 11 | 5 / 95, 11 |
| B_k1.5_f0.30_X10 | 0.30 | 0.00 % | +0.202 | +158.1 | 1.93 | 38 / 50, 12 | 44 / 55, 12 |
| B_k1.5_f0.30_X10 | 0.30 | 0.10 % | +0.183 | +143.7 | 1.83 | 33 / 56, 12 | 38 / 60, 11 |
| B_k1.5_f0.30_X10 | 0.30 | 0.25 % | +0.156 | +122.1 | 1.68 | 27 / 64, 11 | 30 / 69, 11 |
| B_k1.5_f0.20_X10 | 0.20 | 0.00 % | +0.195 | +154.9 | 1.89 | 37 / 28, 164 | 56 / 35, 405 |
| B_k1.5_f0.20_X10 | 0.20 | 0.10 % | +0.176 | +139.4 | 1.79 | 32 / 33, 101 | 50 / 40, 130 |
| B_k1.5_f0.20_X10 | 0.20 | 0.25 % | +0.146 | +116.1 | 1.63 | 26 / 40, 48 | 40 / 51, 12 |
| B_k1.0_f0.30_X10 | 0.30 | 0.00 % | +0.263 | +208.0 | 1.86 | 25 / 72, 11 | 26 / 74, 10 |
| B_k1.0_f0.30_X10 | 0.30 | 0.10 % | +0.237 | +187.6 | 1.75 | 22 / 76, 10 | 22 / 78, 10 |
| B_k1.0_f0.30_X10 | 0.30 | 0.25 % | +0.199 | +156.9 | 1.61 | 17 / 82, 10 | 17 / 83, 10 |
| B_k1.0_f0.20_X10 | 0.20 | 0.00 % | +0.288 | +228.7 | 1.93 | 37 / 46, 38 | 46 / 51, 12 |
| B_k1.0_f0.20_X10 | 0.20 | 0.10 % | +0.259 | +206.0 | 1.82 | 32 / 52, 12 | 39 / 58, 12 |
| B_k1.0_f0.20_X10 | 0.20 | 0.25 % | +0.216 | +171.9 | 1.65 | 26 / 61, 12 | 30 / 69, 11 |
| B_k0.75_f0.30_X10 | 0.30 | 0.00 % | +0.256 | +206.6 | 1.67 | 18 / 81, 10 | 18 / 82, 10 |
| B_k0.75_f0.30_X10 | 0.30 | 0.10 % | +0.224 | +181.0 | 1.57 | 15 / 84, 10 | 15 / 85, 10 |
| B_k0.75_f0.30_X10 | 0.30 | 0.25 % | +0.176 | +142.5 | 1.43 | 11 / 88, 9 | 11 / 89, 9 |
| B_k0.75_f0.20_X10 | 0.20 | 0.00 % | +0.293 | +239.9 | 1.75 | 28 / 63, 11 | 32 / 67, 11 |
| B_k0.75_f0.20_X10 | 0.20 | 0.10 % | +0.258 | +210.7 | 1.64 | 23 / 69, 11 | 26 / 74, 11 |
| B_k0.75_f0.20_X10 | 0.20 | 0.25 % | +0.204 | +166.9 | 1.48 | 18 / 77, 11 | 20 / 80, 11 |
| B_k0.5_f0.30_X10 | 0.30 | 0.00 % | +0.220 | +187.0 | 1.44 | 6 / 94, 10 | 6 / 94, 10 |
| B_k0.5_f0.30_X10 | 0.30 | 0.10 % | +0.177 | +150.7 | 1.34 | 4 / 96, 10 | 4 / 96, 10 |
| B_k0.5_f0.30_X10 | 0.30 | 0.25 % | +0.113 | +96.1 | 1.20 | 2 / 97, 10 | 2 / 98, 10 |
| B_k0.5_f0.20_X10 | 0.20 | 0.00 % | +0.241 | +206.6 | 1.47 | 11 / 86, 11 | 12 / 88, 11 |
| B_k0.5_f0.20_X10 | 0.20 | 0.10 % | +0.196 | +167.4 | 1.36 | 8 / 90, 11 | 9 / 91, 11 |
| B_k0.5_f0.20_X10 | 0.20 | 0.25 % | +0.127 | +108.5 | 1.22 | 5 / 95, 10 | 5 / 95, 10 |
| B_k0.33_f0.30_X10 | 0.30 | 0.00 % | +0.278 | +252.0 | 1.46 | 7 / 92, 11 | 7 / 93, 11 |
| B_k0.33_f0.30_X10 | 0.30 | 0.10 % | +0.216 | +195.6 | 1.34 | 4 / 95, 11 | 4 / 96, 11 |
| B_k0.33_f0.30_X10 | 0.30 | 0.25 % | +0.122 | +111.0 | 1.18 | 1 / 98, 11 | 1 / 99, 11 |
| B_k0.33_f0.20_X10 | 0.20 | 0.00 % | +0.260 | +236.5 | 1.42 | 8 / 88, 11 | 9 / 91, 11 |
| B_k0.33_f0.20_X10 | 0.20 | 0.10 % | +0.197 | +179.0 | 1.30 | 5 / 94, 11 | 5 / 95, 11 |
| B_k0.33_f0.20_X10 | 0.20 | 0.25 % | +0.102 | +92.8 | 1.15 | 2 / 98, 11 | 2 / 98, 11 |

### A variants at f=0.20 and f=0.40 under slippage (pool all, capm 9.5)

| variant | f | slip | 12m | 24m |
|---|---|---|---|---|
| A_k2.0 | 0.20 | 0.00 % | 13 / 10, 119 | 39 / 18, 288 |
| A_k2.0 | 0.20 | 0.10 % | 12 / 12, 107 | 36 / 21, 222 |
| A_k2.0 | 0.20 | 0.25 % | 10 / 15, 92 | 31 / 25, 156 |
| A_k2.0 | 0.40 | 0.00 % | 23 / 58, 11 | 31 / 66, 11 |
| A_k2.0 | 0.40 | 0.10 % | 22 / 60, 11 | 29 / 68, 11 |
| A_k2.0 | 0.40 | 0.25 % | 20 / 62, 11 | 26 / 71, 11 |
| A_k1.5 | 0.20 | 0.00 % | 22 / 21, 123 | 46 / 30, 255 |
| A_k1.5 | 0.20 | 0.10 % | 20 / 23, 107 | 42 / 33, 178 |
| A_k1.5 | 0.20 | 0.25 % | 17 / 27, 85 | 36 / 39, 92 |
| A_k1.5 | 0.40 | 0.00 % | 25 / 68, 10 | 27 / 72, 9 |
| A_k1.5 | 0.40 | 0.10 % | 23 / 70, 10 | 25 / 75, 10 |
| A_k1.5 | 0.40 | 0.25 % | 21 / 73, 10 | 22 / 77, 10 |
| A_k1.25 | 0.20 | 0.00 % | 25 / 30, 97 | 44 / 40, 137 |
| A_k1.25 | 0.20 | 0.10 % | 22 / 33, 78 | 40 / 44, 67 |
| A_k1.25 | 0.20 | 0.25 % | 18 / 38, 54 | 34 / 50, 12 |
| A_k1.25 | 0.40 | 0.00 % | 22 / 75, 10 | 23 / 77, 9 |
| A_k1.25 | 0.40 | 0.10 % | 19 / 77, 10 | 21 / 79, 9 |
| A_k1.25 | 0.40 | 0.25 % | 17 / 80, 10 | 18 / 82, 9 |
| A_k1.0 | 0.20 | 0.00 % | 30 / 34, 93 | 47 / 44, 95 |
| A_k1.0 | 0.20 | 0.10 % | 27 / 39, 64 | 42 / 48, 19 |
| A_k1.0 | 0.20 | 0.25 % | 22 / 45, 31 | 35 / 56, 12 |
| A_k1.0 | 0.40 | 0.00 % | 20 / 78, 10 | 21 / 79, 10 |
| A_k1.0 | 0.40 | 0.10 % | 18 / 80, 9 | 19 / 81, 9 |
| A_k1.0 | 0.40 | 0.25 % | 16 / 83, 9 | 16 / 84, 9 |
| A_k0.75 | 0.20 | 0.00 % | 26 / 51, 12 | 36 / 60, 12 |
| A_k0.75 | 0.20 | 0.10 % | 23 / 57, 12 | 30 / 66, 11 |
| A_k0.75 | 0.20 | 0.25 % | 18 / 65, 11 | 24 / 73, 11 |
| A_k0.75 | 0.40 | 0.00 % | 15 / 84, 10 | 16 / 84, 10 |
| A_k0.75 | 0.40 | 0.10 % | 13 / 86, 9 | 14 / 86, 9 |
| A_k0.75 | 0.40 | 0.25 % | 11 / 89, 9 | 11 / 89, 9 |
| A_k0.5 | 0.20 | 0.00 % | 16 / 77, 11 | 18 / 82, 11 |
| A_k0.5 | 0.20 | 0.10 % | 13 / 82, 11 | 15 / 85, 11 |
| A_k0.5 | 0.20 | 0.25 % | 9 / 87, 11 | 10 / 90, 11 |
| A_k0.5 | 0.40 | 0.00 % | 9 / 91, 10 | 9 / 91, 10 |
| A_k0.5 | 0.40 | 0.10 % | 7 / 92, 10 | 7 / 93, 10 |
| A_k0.5 | 0.40 | 0.25 % | 5 / 95, 10 | 5 / 95, 10 |
| A_k0.33 | 0.20 | 0.00 % | 14 / 82, 11 | 14 / 85, 11 |
| A_k0.33 | 0.20 | 0.10 % | 10 / 86, 11 | 11 / 89, 11 |
| A_k0.33 | 0.20 | 0.25 % | 6 / 92, 11 | 6 / 94, 11 |
| A_k0.33 | 0.40 | 0.00 % | 11 / 87, 11 | 11 / 89, 11 |
| A_k0.33 | 0.40 | 0.10 % | 8 / 90, 11 | 8 / 92, 11 |
| A_k0.33 | 0.40 | 0.25 % | 6 / 94, 10 | 6 / 94, 10 |
| A_k0.25 | 0.20 | 0.00 % | 11 / 86, 11 | 12 / 88, 11 |
| A_k0.25 | 0.20 | 0.10 % | 8 / 90, 11 | 8 / 92, 11 |
| A_k0.25 | 0.20 | 0.25 % | 5 / 95, 11 | 5 / 95, 11 |
| A_k0.25 | 0.40 | 0.00 % | 10 / 87, 11 | 11 / 89, 11 |
| A_k0.25 | 0.40 | 0.10 % | 8 / 91, 11 | 8 / 92, 11 |
| A_k0.25 | 0.40 | 0.25 % | 5 / 95, 11 | 5 / 95, 11 |


## T3b. Stop timing: management on 1h candles against the lab as is (4h bars)

`LAB_STOP_HOURLY=1`: the exit test, partial, ratchet (best price, break-even, keep, trail) and the pyramid adds with their stop rule run on each 1h candle inside the signal bar, in order; entries, signal exits, the daily-RSI lock and funding stay on the 4h bar. A stop that a candle moves is tested from the NEXT candle (within a candle a touch of both stop and the favourable extreme still resolves as the stop). The initial stop is set at the entry (the 4h close) and tested from the next candle in both modes, so what this changes is how fast break-even, keep, trail and add-stops follow the price. 5-minute data is not used: the live bot polls every 5 minutes, so this is a bound on the lag, not the live behaviour.

Cells: P(goal) / P(ruin) %, median end equity; pool all, capm 9.5, 3 slots, f=0.30 for A rows and the f of the B row.

| variant | f | n lab / hourly | avg R lab | avg R hourly | total R lab | total R hourly | win % lab / hourly | 12m lab | 12m hourly | 24m lab | 24m hourly |
|---|---|---|---|---|---|---|---|---|---|---|---|
| A_k2.0 | 0.30 | 664 / 707 | +0.101 | +0.085 | +67.0 | +60.1 | 66.3 / 72.1 | 22 / 34, 72 | 20 / 42, 40 | 40 / 45, 47 | 35 / 56, 12 |
| A_k1.5 | 0.30 | 666 / 709 | +0.137 | +0.117 | +91.6 | +82.8 | 66.1 / 72.1 | 27 / 47, 22 | 27 / 50, 13 | 37 / 57, 12 | 37 / 59, 11 |
| A_k1.25 | 0.30 | 670 / 712 | +0.160 | +0.135 | +107.0 | +96.3 | 65.1 / 71.3 | 25 / 59, 12 | 25 / 61, 11 | 31 / 67, 11 | 30 / 68, 11 |
| A_k1.0 | 0.30 | 676 / 718 | +0.208 | +0.177 | +140.6 | +127.3 | 63.0 / 69.4 | 26 / 65, 11 | 25 / 66, 11 | 29 / 70, 11 | 28 / 71, 11 |
| A_k0.75 | 0.30 | 703 / 741 | +0.230 | +0.195 | +161.4 | +144.9 | 57.3 / 63.8 | 20 / 77, 10 | 20 / 76, 10 | 21 / 79, 10 | 21 / 79, 10 |
| A_k0.5 | 0.30 | 761 / 797 | +0.239 | +0.198 | +182.0 | +158.1 | 47.7 / 54.2 | 11 / 88, 10 | 10 / 89, 10 | 11 / 89, 10 | 10 / 90, 10 |
| A_k0.33 | 0.30 | 815 / 852 | +0.336 | +0.277 | +273.5 | +236.2 | 40.4 / 46.2 | 11 / 87, 11 | 9 / 87, 11 | 11 / 88, 11 | 10 / 90, 11 |
| A_k0.25 | 0.30 | 869 / 905 | +0.335 | +0.263 | +291.2 | +237.6 | 34.8 / 39.9 | 11 / 86, 11 | 8 / 89, 11 | 11 / 89, 11 | 8 / 91, 11 |
| B_k1.5_f0.30_X10 | 0.30 | 784 / 908 | +0.202 | +0.125 | +158.1 | +113.3 | 59.2 / 69.2 | 38 / 50, 12 | 28 / 59, 11 | 44 / 55, 12 | 34 / 65, 11 |
| B_k1.5_f0.20_X10 | 0.20 | 793 / 923 | +0.195 | +0.112 | +154.9 | +103.4 | 58.4 / 69.0 | 37 / 28, 164 | 25 / 30, 89 | 56 / 35, 405 | 44 / 41, 96 |
| B_k1.0_f0.30_X10 | 0.30 | 790 / 905 | +0.263 | +0.163 | +208.0 | +147.9 | 57.3 / 66.7 | 25 / 72, 11 | 18 / 79, 10 | 26 / 74, 10 | 19 / 81, 10 |
| B_k1.0_f0.20_X10 | 0.20 | 794 / 917 | +0.288 | +0.163 | +228.7 | +149.6 | 56.0 / 66.2 | 37 / 46, 38 | 25 / 55, 12 | 46 / 51, 12 | 33 / 63, 11 |
| B_k0.75_f0.30_X10 | 0.30 | 808 / 914 | +0.256 | +0.148 | +206.6 | +135.2 | 54.0 / 62.9 | 18 / 81, 10 | 15 / 83, 10 | 18 / 82, 10 | 16 / 84, 10 |
| B_k0.75_f0.20_X10 | 0.20 | 818 / 935 | +0.293 | +0.166 | +239.9 | +154.9 | 52.8 / 61.9 | 28 / 63, 11 | 22 / 68, 11 | 32 / 67, 11 | 25 / 74, 11 |
| B_k0.5_f0.30_X10 | 0.30 | 851 / 940 | +0.220 | +0.101 | +187.0 | +94.9 | 47.0 / 55.1 | 6 / 94, 10 | 6 / 93, 10 | 6 / 94, 10 | 6 / 94, 10 |
| B_k0.5_f0.20_X10 | 0.20 | 856 / 951 | +0.241 | +0.104 | +206.6 | +99.1 | 45.1 / 54.3 | 11 / 86, 11 | 8 / 86, 11 | 12 / 88, 11 | 9 / 90, 11 |
| B_k0.33_f0.30_X10 | 0.30 | 907 / 997 | +0.278 | +0.096 | +252.0 | +95.6 | 41.0 / 48.0 | 7 / 92, 11 | 6 / 92, 11 | 7 / 93, 11 | 6 / 94, 11 |
| B_k0.33_f0.20_X10 | 0.20 | 909 / 1000 | +0.260 | +0.078 | +236.5 | +78.0 | 40.5 / 47.9 | 8 / 88, 11 | 7 / 88, 11 | 9 / 91, 11 | 8 / 92, 11 |

### Share of stop exits that happen at a stop that has been moved (reason stop, exit above the initial stop) and the hold time

| variant | stop exits lab / hourly, % | at initial stop lab / hourly, % | median hold h lab / hourly |
|---|---|---|---|
| A_k2.0 | 75 / 76 | 0 / 0 | 32 / 29 |
| A_k1.5 | 79 / 79 | 8 / 8 | 32 / 28 |
| A_k1.25 | 84 / 85 | 15 / 15 | 28 / 24 |
| A_k1.0 | 89 / 89 | 22 / 21 | 24 / 21 |
| A_k0.75 | 93 / 94 | 32 / 32 | 20 / 16 |
| A_k0.5 | 96 / 96 | 45 / 43 | 12 / 11 |
| A_k0.33 | 97 / 97 | 55 / 52 | 8 / 7 |
| A_k0.25 | 97 / 98 | 62 / 59 | 8 / 5 |
| B_k1.5_f0.30_X10 | 84 / 85 | 9 / 8 | 20 / 13 |
| B_k1.5_f0.20_X10 | 84 / 85 | 9 / 8 | 20 / 13 |
| B_k1.0_f0.30_X10 | 93 / 93 | 21 / 21 | 16 / 12 |
| B_k1.0_f0.20_X10 | 93 / 93 | 21 / 20 | 16 / 11 |
| B_k0.75_f0.30_X10 | 97 / 98 | 31 / 30 | 16 / 10 |
| B_k0.75_f0.20_X10 | 98 / 98 | 31 / 30 | 16 / 10 |
| B_k0.5_f0.30_X10 | 99 / 99 | 43 / 41 | 12 / 7 |
| B_k0.5_f0.20_X10 | 99 / 99 | 43 / 41 | 12 / 7 |
| B_k0.33_f0.30_X10 | 99 / 99 | 53 / 50 | 8 / 5 |
| B_k0.33_f0.20_X10 | 99 / 99 | 53 / 50 | 8 / 5 |


## Reading of the tables (no recommendation)

* **Edge per risk unit vs account outcome.** R is in units of each variant's own risk at the stop. The gain in total R as k falls is real in those units (A: +91.6 at k=1.5, +140.6 at 1.0, +182.0 at 0.5, +291.2 at 0.25), but the account sees the path: more trades end at a full loss (median R -1.05 at k=0.33, -1.08 at 0.25 against +0.04 at 1.5) and the longest losing streak grows from 9 to 14. At f=0.30 five full losses in a row (0.7^5 = 0.17 of the account) take 54 below the ruin line of 12, which is why P(ruin) climbs with every step down in k even where avg R rises.
* **Where a tighter stop helps, and what it costs.** For k = 0.5, 0.33 and 0.25 every cell of the A tables (both pools, f = 0.20 / 0.30 / 0.40, 12 and 24 m, capm 9.5 and 15.8) has P(goal) at or below and P(ruin) at or above k=1.5. k=0.75 as well except 4 cells, all f=0.20 at 12 m: P(goal)/P(ruin) at 12 m 26/51 against 22/21. The only place k=1.0 is ahead of k=1.5 in P(goal) is f=0.20: 12 m 30/34 against 22/21, 24 m 47/44 against 46/30, with ruin about 14 points higher (double bootstrap at 24 m: goal +1.4 [-7.2, +8.8], ruin +11.9 [+5.4, +22.4]).
* **Wider stop.** k=2.0 has the lowest ruin of the grid at f=0.20 and f=0.30 (T2) and the lowest total R and avg R of the no-pyramid rows; at f=0.30 24 m its P(goal) is level with k=1.5 and its ruin 12 points lower; at f=0.20 its P(goal) is 7 points lower, its ruin 12 points lower (double bootstrap in the table above). It is not on the brief's list as a candidate but is in the grid.
* **The pyramid with a tighter stop** is behind the pyramid at k=1.5 in every B cell (k = 1.0 / 0.75 / 0.5 / 0.33, both f, both X, both pools, 12 and 24 m: P(goal) at or below and P(ruin) at or above the k=1.5 row). The worst single trade grows from -1.1 R at k=1.5 to -1.5 (k=1.0), -1.6 (0.5) and -3.0 (0.33, X=20), because an add made before the stop has moved can be stopped at the first stop. Whether adds are stopped within one bar was not measured in this study (the pyramid study measured 50-69 % within one bar, depending on N and the keep share).
* **What to distrust most:** (a) the choice of k and f from the same history they are tested on; (b) T3b: with the pyramid the total R of the live reference falls from +158.1 to +113.3 (-28 %) and 24 m from 44/55 to 34/65 when stops and adds are managed hourly, so a live setting with adds depends on how fast the live stop follows; (c) the caps are per slot: three slots at 9.5x each can carry about 28x notional, while the bootstrap treats the slots as independent and ignores margin availability; (d) the pools rank rows differently (live reference 24 m: all months 44/55, 2023+ 37/62) and the rolling real-order starts (T2) are few and overlapping.

## Files

* Report: `docs/lab-2026-12-10/stop_report.md`; scripts `docs/lab-2026-12-10/s_*.py|sh`, `sload.py`; trade lists, add logs, pickles and table fragments in `SIM/sout/` (`SIM` = `/tmp/claude-0/s/992696304241/scratchpad/labsim`, not committed: ~600 CSV files).
* Run: `s_run.sh` (one lab run), `s_runjobs.py A|B|HA|HB|<jobfile>` (all windows), `s_an1.py` (T1), `s_an2.py` (T2, T3a), `s_an3.py` (double bootstrap), `s_an4.py` (T3b), `s_report.py` (this file). `s_lib.py`, `sload.py`, `simlib54.py` are the helpers.
