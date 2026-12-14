# Maker-side (resting limit order) tactics on 5m candles: backtest report

## Summary

1. NOTHING PASSES. All 594 pre-declared configurations (7 families) lose money on DEV (2021-01 to 2024-06) at the 2 bps maker fee, and also at a 0 bps maker fee (best of all 594: -4.46 bps/trade) and with taker 5 bps. Zero configurations had mean net > 0, so zero reached the t>=3 bar.
2. No qualified finalist exists. To report TEST once anyway, the 8 least-bad DEV configurations (best mean per family, plus best two-sided wick catcher) were frozen in finalists.json (all flagged qualified=false) and run once on TEST (2024-07 to 2026-11). All 8 lose on TEST too, in every pair (0 of 7 positive pairs each), at 0 and 2 bps maker fee, under stress costs and under the harsher fill model.
3. Best DEV mean net per trade by family (2 bps maker, 4 bps taker): wick catcher -8.8, bands -13.0, flush bids -13.9, passive entry -10.2, symmetric grid -8.3, imbalance fade -8.9, BTC lead-lag -11.7 bps.
4. The loss is not a fee problem. Before ANY cost (zero fees, zero slippage) the best configs average -2.1 to -7.7 bps per trade on DEV (finalist table, column gross). It is adverse selection: a resting limit fills when price trades through it, and what follows is on average against the fill. Limit take-profits win +13 to +84 bps (17-94 % of trades, depending on family) but stop-outs lose -47 to -182 bps (6-35 % of trades) and time exits lose on average (decomposition table).
5. Even the most generous fill model (fill when price merely touches the limit, 0 bps maker fee, 4 bps taker; DEV only, dev_touchfill_diag.json) leaves every finalist negative net (-2.4 to -9.4 bps) and gross within -0.3 to -5.7 bps. Nearest to zero gross: imbalance fade -0.26 bps, with only 7 000 trades.
6. The harsher fill model (2 bps through, drop the best 30 % of fills) makes things much worse (-23 to -58 bps), as expected; stress costs (x1.5 taker and slippage) cost a further 0.3-3 bps.
7. Results are stable across the three periods: DEV and TEST means differ by 0.5 to 1.4 bps per family, same sign in every year (2021-2026) and every pair. This is not a dataset or regime quirk.
8. Trend filter does not rescue the wick catcher: with-trend, against-trend and both-sides families all average -9 to -13 bps over their grids (F1 table). Quiet-regime filter on bands likewise does not (best bands is a quiet-regime config at -12.9).
9. What this does not rule out: strategies that rely on queue priority at the best bid/ask, rebates beyond maker 0 bps, order-book information (depth, imbalance at the touch) or sub-minute reaction. The bot polls once a minute and the data has only 1-minute bars; none of that can be tested here.
10. Maker execution alone (family 4) does cut costs (4 bps taker on entry becomes 2 bps maker), but the fill selection costs more than that: mean gross of the passive breakout entry is -3.1 bps on DEV and -3.5 bps on TEST.
11. Confidence: high that a positive edge is not available from these tactics under the stated fill and stop model (594 configs, 3.5 years DEV, 2.4 years TEST, 7 pairs, 0/594 positive). Medium on the absolute level of the loss, which depends on the pessimistic one-minute rules (stop wins ties, 1 bp through, entry and stop in one bar = stopped). Even without those rules (touch fills, 0 fees) nothing turns positive.
12. Leak checks: 200 random DEV timestamps, 10 configs, 16 000 order comparisons, plus 200 trigger-timestamps, 1 200 comparisons: 0 mismatches between orders from truncated and full data.
13. Recommendation for the bot: do not build resting-limit tactics of these kinds on 5-minute candles. Nothing here supports changing the live strategy.
14. Configurations tried: 594 in total (F1 270, F2 128, F3 48, F4 96, F5 32, F6a 12, F6b 8). 8 run on TEST, once. No second round.
15. Not verified: the USDC contracts (USDT perpetuals used as proxy, per task), real queue position, real partial fills, real post-only rejects, funding payments (not included; holds are mean 3 to 40 minutes), and the 2 bps maker fee being the right standard rate.

## Method (what was simulated)

- Data: 1-minute klines of 7 USDT perpetuals, 2020-12 to 2026-12, downloaded from data.binance.vision (all 7 pairs, the whole period, 595 files; 7 daily files for 2026-12-14 did not exist yet; XRP and SOL have a 5-day gap, filled flat at the previous close). 5-minute bars are built from the 1-minute bars (bar k = minutes 5k..5k+4). DEV runs load only data before 2024-07-01; TEST data was first loaded by final.py after finalists.json was written.
- Orders are decided at a 5-minute close (inputs: bars up to and including it). They are live from the 1-minute bar starting one minute after the close for exactly five 1-minute bars; the next decision replaces or cancels them with the same one-minute lag. Order lifetime of K bars (families 3, 4, 6) is implemented by re-issuing the same order at the next decisions unless a newer order replaces it. Each order fills at most once.
- Post-only sanity: a buy limit must be <= the decision bar's close, a sell limit >= it, else no order.
- Fill: buy fills at the limit if a 1-minute low is <= limit x (1 - 1 bp) (2 bps in the harsher model). Mirror for sells. Exits by limit use the same rule and are live from the bar after the fill.
- Stops: stop-market, trigger when the bar trades at the stop; fill at the stop minus 5 bps (or at the open if the bar opened through), taker fee. Entry and own stop in the same 1-minute bar = stopped. If stop and take-profit are touched in the same bar the stop wins. Time exit: market at the open of the bar N x 5 minutes after the fill, taker fee plus slippage 1 bp (BTC, ETH) or 2 bps (others).
- One position per pair for F1-F4 and F6 (a second signal while in a position is ignored; the cancel of the other-side order is treated as instant, a small simplification). F5 allows one long and one short at the same time, each with a floating exit quote at close +/- e x ATR re-set every 5-minute bar, a fixed stop from the fill, and a time flatten.
- Costs: net bps are of entry notional. Maker 2 bps per maker fill (0 bps reported as "maker 0"), taker 4 bps (5 bps reported as "taker 5"), stress = taker fee and all slippage x1.5 with 2 bps maker. Funding not included.
- Harsher fill model: 2 bps through, then the 30 % best trades by net P&L are dropped (pooled over pairs).
- Statistics: orders = order instances that were live while the pair was flat; fill % = trades / orders (above 100 % is impossible since each order fills at most once; includes both sides); t = mean of daily P&L sums (all 7 pairs, days without trades count as zero, daily sum of net bps) / its standard error; R = net return / stop distance; worst day and max drawdown are in bps of notional summed over pairs (one unit of notional per trade).
- ATR = 14-bar simple mean of true range on 5-minute bars (bar included). Trend = sign(previous completed daily close minus its EMA200 span-200 weighted from the start of data; first 100 days no trend, no trade in trend modes).
- Engine unit tests (t_engine.py): not-live-yet bar does not fill, 1 bp rule, TP, entry and stop same bar, stop beats TP, time exit, open gap through the stop, order expiry after five bars: all pass.

## Pre-declared grids (written in grids.py before any run)

- F1_wick (270 configs): a=[0.5, 1, 1.5, 2, 3], b=[0.5, 1, 2], c=[1, 2, 3], N=[6, 12], mode=['both', 'with', 'against']
- F2_bands (128 configs): W=[48, 144], mtype=['ema', 'vwap'], k=[1.5, 2, 2.5, 3], s=[1, 2], N=[12, 36], quiet=[0, 1]
- F3_flush (48 configs): m=[2, 3], q=[2, 3], d=[0, 0.5, 1], K=[3], b=[1, 2], c=[1.5, 3], N=[12]
- F4_passive (96 configs): sp=[('brk', 48), ('brk', 96), ('mom', 1.5), ('mom', 2.5)], p=[0, 0.25, 0.5], K=[1, 3], b=[1.5, 3], N=[12, 36]
- F5_grid (32 configs): a=[0.5, 1, 1.5, 2], e=[0, 0.5], c=[2, 4], N=[12, 36]
- F6a_imbalance (12 configs): x=[0.3, 0.5], d=[0.25, 0.5, 1], K=[3], b=[1, 2], N=[12]
- F6b_lead (8 configs): x=[1.5, 2.5], d=[0, 0.25], K=[3], b=[1, 2], N=[12]

Family definitions: F1 wick catcher: buy limit close - a ATR, sell limit close + a ATR, TP at fill -/+ b ATR, stop c ATR beyond the fill, time exit N bars; modes both-always, with-trend only, against-trend only. F2 bands: mean = EMA(W) or rolling VWAP(W) of 5m bars, sigma = rolling std of close over W, limits at mean -/+ k sigma, TP = the mean at decision, stop at mean -/+ (k+s) sigma, quiet filter = efficiency ratio over 48 bars < 0.25. F3 flush: down bar with body >= m ATR and volume >= q x median(288) -> buy limit d ATR below that bar's low, live K=3 decisions (squeeze mirror on up bars); the "ladder" is reduced to one level per run (different depths d are different runs), because the engine holds one entry order per side. F4 passive entry: signal = close beyond the prior 48/96-bar channel, or 12-bar return / (ATR x sqrt 12) >= z (1.5, 2.5); entry limit close -/+ p ATR, live K decisions, TP b ATR, stop 2 ATR, time exit N. F5 grid: bids/asks at close -/+ a ATR, exit quote close +/- e ATR re-set every bar, stop c ATR, flatten after N bars. F6a imbalance fade (own idea): taker-buy share of a 5m bar with imbalance <= -x and volume >= median -> buy limit d ATR below close (mirror), expecting that exhausted aggressive sellers get absorbed (liquidity-provision reversal). F6b lead-lag (own idea): BTC bar moved >= x BTC-ATR and this pair moved less than half as much -> passive entry in BTC's direction, expecting the laggard to catch up.

## DEV tables per family (best 6 of each family by mean net, 2 bps maker / 4 bps taker; DEV 2021-01 to 2024-06)


**F1_wick**: 270 configs, mean>0 in 0, t>=3 in 0, median of means -11.5, worst -24.7 bps

| config | trades | /day | fill % | mean | median | win % | PF | daily t | R | hold min | worst day | worst trade | max DD | pairs+ | mean m0 | mean tk5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| {"a": 1.5, "b": 0.5, "c": 3, "N": 6, "mode": "with"} | 112834 | 88.4 | 5.0 | -8.82 | 6.33 | 72.3 | 0.53 | -27.3 | -0.15 | 8.1 | -14340 | -2053 | 995863 | 0/7 | -5.32 | -9.07 |
| {"a": 1.5, "b": 0.5, "c": 2, "N": 6, "mode": "with"} | 119476 | 93.6 | 5.2 | -8.96 | 5.83 | 68.9 | 0.52 | -32.6 | -0.23 | 6.3 | -12986 | -1372 | 1070202 | 0/7 | -5.53 | -9.24 |
| {"a": 1.5, "b": 0.5, "c": 2, "N": 12, "mode": "with"} | 119341 | 93.5 | 5.2 | -9.03 | 6.15 | 70.7 | 0.52 | -32.3 | -0.23 | 7.0 | -13254 | -1372 | 1077336 | 0/7 | -5.56 | -9.29 |
| {"a": 1.5, "b": 0.5, "c": 3, "N": 12, "mode": "with"} | 112127 | 87.8 | 5.0 | -9.04 | 6.85 | 75.6 | 0.53 | -26.9 | -0.15 | 10.0 | -14917 | -2053 | 1013732 | 0/7 | -5.46 | -9.25 |
| {"a": 2, "b": 1, "c": 2, "N": 6, "mode": "with"} | 52864 | 41.4 | 2.3 | -9.09 | 9.20 | 59.0 | 0.65 | -18.6 | -0.25 | 8.4 | -10040 | -1420 | 480847 | 0/7 | -5.94 | -9.51 |
| {"a": 2, "b": 1, "c": 3, "N": 6, "mode": "with"} | 50382 | 39.5 | 2.2 | -9.12 | 11.18 | 63.4 | 0.67 | -15.7 | -0.16 | 10.9 | -11648 | -2125 | 459685 | 0/7 | -5.89 | -9.50 |

**F2_bands**: 128 configs, mean>0 in 0, t>=3 in 0, median of means -19.2, worst -24.2 bps

| config | trades | /day | fill % | mean | median | win % | PF | daily t | R | hold min | worst day | worst trade | max DD | pairs+ | mean m0 | mean tk5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| {"W": 144, "mtype": "ema", "k": 1.5, "s": 2, "N": 12, "quiet": 1} | 72279 | 56.6 | 2.3 | -12.95 | -4.24 | 47.2 | 0.69 | -23.2 | -0.15 | 47.0 | -8593 | -2554 | 936103 | 0/7 | -10.61 | -13.78 |
| {"W": 144, "mtype": "ema", "k": 1.5, "s": 2, "N": 12, "quiet": 0} | 77942 | 61.0 | 2.3 | -13.02 | -4.07 | 47.3 | 0.69 | -23.7 | -0.14 | 47.7 | -9184 | -2554 | 1014948 | 0/7 | -10.70 | -13.86 |
| {"W": 144, "mtype": "vwap", "k": 1.5, "s": 2, "N": 12, "quiet": 1} | 78043 | 61.1 | 2.6 | -13.84 | -5.20 | 46.6 | 0.67 | -25.9 | -0.15 | 47.4 | -8092 | -2448 | 1079955 | 0/7 | -11.50 | -14.67 |
| {"W": 144, "mtype": "vwap", "k": 1.5, "s": 2, "N": 12, "quiet": 0} | 83803 | 65.6 | 2.6 | -13.88 | -5.08 | 46.7 | 0.67 | -26.7 | -0.14 | 47.9 | -10631 | -2640 | 1163057 | 0/7 | -11.56 | -14.72 |
| {"W": 144, "mtype": "ema", "k": 1.5, "s": 2, "N": 36, "quiet": 1} | 53749 | 42.1 | 2.1 | -14.57 | 0.82 | 50.2 | 0.75 | -15.9 | -0.17 | 94.5 | -12776 | -4183 | 783345 | 0/7 | -11.85 | -15.21 |
| {"W": 48, "mtype": "ema", "k": 1.5, "s": 2, "N": 12, "quiet": 0} | 158394 | 124.0 | 5.6 | -14.69 | -8.34 | 46.4 | 0.62 | -44.3 | -0.26 | 33.8 | -11872 | -3457 | 2327202 | 0/7 | -12.05 | -15.37 |

**F3_flush**: 48 configs, mean>0 in 0, t>=3 in 0, median of means -23.1, worst -30.4 bps

| config | trades | /day | fill % | mean | median | win % | PF | daily t | R | hold min | worst day | worst trade | max DD | pairs+ | mean m0 | mean tk5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| {"m": 2, "q": 2, "d": 1, "K": 3, "b": 1, "c": 3, "N": 12} | 9710 | 7.6 | 16.7 | -13.89 | 17.06 | 66.4 | 0.65 | -8.7 | -0.17 | 10.8 | -7770 | -1786 | 137058 | 0/7 | -10.57 | -14.23 |
| {"m": 2, "q": 2, "d": 0.5, "K": 3, "b": 1, "c": 3, "N": 12} | 12800 | 10.0 | 23.6 | -14.53 | 16.23 | 65.3 | 0.64 | -11.4 | -0.18 | 13.1 | -5433 | -1735 | 186563 | 0/7 | -11.23 | -14.88 |
| {"m": 2, "q": 3, "d": 1, "K": 3, "b": 1, "c": 3, "N": 12} | 8167 | 6.4 | 16.7 | -14.84 | 17.79 | 66.2 | 0.64 | -8.5 | -0.17 | 10.3 | -6364 | -1786 | 123124 | 0/7 | -11.52 | -15.18 |
| {"m": 2, "q": 3, "d": 0.5, "K": 3, "b": 1, "c": 3, "N": 12} | 10635 | 8.3 | 23.2 | -15.22 | 17.23 | 65.2 | 0.63 | -10.3 | -0.18 | 12.4 | -5036 | -1735 | 162482 | 0/7 | -11.93 | -15.57 |
| {"m": 2, "q": 2, "d": 1, "K": 3, "b": 2, "c": 3, "N": 12} | 8749 | 6.9 | 15.9 | -15.65 | 4.79 | 51.4 | 0.71 | -7.4 | -0.19 | 22.4 | -9412 | -1786 | 139773 | 0/7 | -12.76 | -16.20 |
| {"m": 2, "q": 3, "d": 1, "K": 3, "b": 2, "c": 3, "N": 12} | 7351 | 5.8 | 15.8 | -16.59 | 4.63 | 51.2 | 0.71 | -7.0 | -0.20 | 21.6 | -8007 | -1786 | 124949 | 0/7 | -13.70 | -17.14 |

**F4_passive**: 96 configs, mean>0 in 0, t>=3 in 0, median of means -19.9, worst -91.9 bps

| config | trades | /day | fill % | mean | median | win % | PF | daily t | R | hold min | worst day | worst trade | max DD | pairs+ | mean m0 | mean tk5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| {"sp": ["brk", 48], "p": 0.5, "K": 1, "b": 1.5, "N": 12} | 71008 | 55.6 | 57.0 | -10.21 | -0.09 | 50.0 | 0.74 | -22.6 | -0.17 | 28.5 | -10403 | -2162 | 727498 | 0/7 | -7.29 | -10.75 |
| {"sp": ["brk", 48], "p": 0.5, "K": 1, "b": 1.5, "N": 36} | 70517 | 55.2 | 56.9 | -10.35 | 16.00 | 54.3 | 0.77 | -20.6 | -0.18 | 37.4 | -10521 | -2164 | 734136 | 0/7 | -7.28 | -10.81 |
| {"sp": ["brk", 48], "p": 0.5, "K": 3, "b": 1.5, "N": 12} | 85570 | 67.0 | 51.4 | -10.40 | -2.07 | 49.5 | 0.73 | -25.7 | -0.18 | 29.0 | -9219 | -2162 | 894127 | 0/7 | -7.50 | -10.95 |
| {"sp": ["brk", 48], "p": 0.5, "K": 3, "b": 1.5, "N": 36} | 84882 | 66.5 | 51.3 | -10.58 | 15.03 | 53.9 | 0.76 | -23.2 | -0.19 | 38.4 | -9336 | -2164 | 904172 | 0/7 | -7.51 | -11.04 |
| {"sp": ["brk", 48], "p": 0.5, "K": 1, "b": 3, "N": 12} | 60831 | 47.6 | 57.2 | -10.97 | -23.19 | 38.6 | 0.76 | -19.8 | -0.19 | 38.9 | -8194 | -2162 | 674139 | 0/7 | -8.53 | -11.75 |
| {"sp": ["brk", 48], "p": 0.5, "K": 3, "b": 3, "N": 12} | 71115 | 55.7 | 52.3 | -11.29 | -22.89 | 38.4 | 0.74 | -21.8 | -0.20 | 39.2 | -8010 | -2162 | 810012 | 0/7 | -8.86 | -12.07 |

**F5_grid**: 32 configs, mean>0 in 0, t>=3 in 0, median of means -11.9, worst -16.5 bps

| config | trades | /day | fill % | mean | median | win % | PF | daily t | R | hold min | worst day | worst trade | max DD | pairs+ | mean m0 | mean tk5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| {"a": 1, "e": 0.5, "c": 4, "N": 36} | 518783 | 406.3 | 12.7 | -8.34 | -0.53 | 48.9 | 0.57 | -51.9 | -0.09 | 11.4 | -37113 | -4094 | 4328819 | 0/7 | -4.46 | -8.40 |
| {"a": 1, "e": 0.5, "c": 4, "N": 12} | 519147 | 406.5 | 12.7 | -8.35 | -0.53 | 48.9 | 0.57 | -52.0 | -0.09 | 11.4 | -36787 | -4094 | 4333556 | 0/7 | -4.47 | -8.41 |
| {"a": 0.5, "e": 0.5, "c": 4, "N": 36} | 1041474 | 815.6 | 36.0 | -8.86 | -1.66 | 46.5 | 0.54 | -86.7 | -0.09 | 12.7 | -33411 | -4313 | 9224378 | 0/7 | -4.94 | -8.90 |
| {"a": 0.5, "e": 0.5, "c": 4, "N": 12} | 1043361 | 817.0 | 36.0 | -8.86 | -1.66 | 46.5 | 0.54 | -86.8 | -0.09 | 12.7 | -33641 | -4313 | 9245443 | 0/7 | -4.95 | -8.91 |
| {"a": 1.5, "e": 0.5, "c": 4, "N": 36} | 218869 | 171.4 | 4.6 | -8.98 | 0.17 | 50.3 | 0.59 | -31.9 | -0.11 | 10.0 | -22386 | -3895 | 1965284 | 0/7 | -5.15 | -9.06 |
| {"a": 1.5, "e": 0.5, "c": 4, "N": 12} | 218910 | 171.4 | 4.6 | -8.99 | 0.16 | 50.3 | 0.59 | -31.9 | -0.11 | 9.9 | -22386 | -3895 | 1967447 | 0/7 | -5.16 | -9.07 |

**F6a_imbalance**: 12 configs, mean>0 in 0, t>=3 in 0, median of means -10.6, worst -13.1 bps

| config | trades | /day | fill % | mean | median | win % | PF | daily t | R | hold min | worst day | worst trade | max DD | pairs+ | mean m0 | mean tk5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| {"x": 0.5, "d": 1, "K": 3, "b": 1, "N": 12} | 6284 | 4.9 | 13.4 | -8.88 | 3.99 | 56.3 | 0.52 | -15.2 | -0.40 | 17.3 | -1002 | -451 | 56377 | 0/7 | -5.74 | -9.31 |
| {"x": 0.5, "d": 0.5, "K": 3, "b": 1, "N": 12} | 10512 | 8.2 | 26.9 | -9.31 | 3.85 | 55.4 | 0.51 | -19.5 | -0.38 | 20.8 | -1063 | -456 | 98058 | 0/7 | -6.21 | -9.76 |
| {"x": 0.5, "d": 0.25, "K": 3, "b": 1, "N": 12} | 12875 | 10.1 | 38.6 | -9.93 | 3.08 | 53.8 | 0.49 | -21.2 | -0.39 | 22.5 | -1364 | -458 | 128162 | 0/7 | -6.86 | -10.39 |
| {"x": 0.3, "d": 1, "K": 3, "b": 1, "N": 12} | 53864 | 42.2 | 14.2 | -9.99 | 7.77 | 58.2 | 0.59 | -30.4 | -0.28 | 16.7 | -3857 | -1250 | 538769 | 0/7 | -6.84 | -10.41 |
| {"x": 0.5, "d": 1, "K": 3, "b": 2, "N": 12} | 6027 | 4.7 | 13.4 | -10.23 | -13.88 | 41.1 | 0.57 | -14.5 | -0.45 | 29.6 | -1002 | -451 | 61769 | 0/7 | -7.57 | -10.90 |
| {"x": 0.3, "d": 0.5, "K": 3, "b": 1, "N": 12} | 87065 | 68.2 | 29.6 | -10.28 | 7.18 | 56.8 | 0.58 | -36.5 | -0.27 | 20.7 | -5429 | -1289 | 894659 | 0/7 | -7.17 | -10.72 |

**F6b_lead**: 8 configs, mean>0 in 0, t>=3 in 0, median of means -14.0, worst -16.4 bps

| config | trades | /day | fill % | mean | median | win % | PF | daily t | R | hold min | worst day | worst trade | max DD | pairs+ | mean m0 | mean tk5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| {"x": 2.5, "d": 0.25, "K": 3, "b": 1, "N": 12} | 3400 | 2.7 | 48.4 | -11.70 | 7.60 | 56.3 | 0.61 | -6.9 | -0.26 | 21.6 | -2185 | -2033 | 40471 | 0/7 | -8.59 | -12.15 |
| {"x": 2.5, "d": 0.25, "K": 3, "b": 2, "N": 12} | 3147 | 2.5 | 50.2 | -12.40 | -17.06 | 41.8 | 0.67 | -5.7 | -0.28 | 32.5 | -2574 | -2033 | 39776 | 0/7 | -9.73 | -13.06 |
| {"x": 1.5, "d": 0.25, "K": 3, "b": 1, "N": 12} | 19661 | 15.4 | 47.6 | -12.70 | 7.48 | 55.9 | 0.59 | -17.4 | -0.25 | 23.7 | -4460 | -2866 | 250079 | 0/7 | -9.62 | -13.16 |
| {"x": 1.5, "d": 0.25, "K": 3, "b": 2, "N": 12} | 18090 | 14.2 | 49.0 | -13.14 | -17.58 | 41.5 | 0.65 | -14.4 | -0.27 | 34.8 | -4676 | -2866 | 238389 | 0/7 | -10.51 | -13.83 |
| {"x": 2.5, "d": 0, "K": 3, "b": 1, "N": 12} | 3810 | 3.0 | 61.0 | -14.90 | 6.56 | 54.2 | 0.54 | -8.5 | -0.30 | 21.3 | -3457 | -1983 | 57079 | 0/7 | -11.83 | -15.36 |
| {"x": 1.5, "d": 0, "K": 3, "b": 1, "N": 12} | 22114 | 17.3 | 62.4 | -15.83 | 5.34 | 53.2 | 0.53 | -21.9 | -0.30 | 23.8 | -4531 | -2972 | 350682 | 0/7 | -12.79 | -16.31 |

(F1 by mode, mean of grid means: 
against: -11.8 bps (best -9.5); both: -13.0 bps (best -9.3); with: -11.3 bps (best -8.8))

## Finalists table (near-misses only; none met the DEV bar), DEV vs TEST

Columns: mean net bps per trade. base = maker 2 / taker 4; m0 = maker 0; tk5 = taker 5; stress = taker and slippage x1.5; harsh = 2 bps through and best 30 % dropped; gross = no fees, no slippage; pairs+ = pairs with positive mean (of 7).

| config | period | trades | /day | fill % | base | t | median | win % | PF | m0 | tk5 | stress | harsh | gross | pairs+ | hold | worst day | worst trade | max DD |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| F1_wick {"a": 1.5, "b": 0.5, "c": 3, "N": 6, "mode": "with"} | DEV | 112834 | 88.4 | 5.0 | -8.82 | -27.3 | 6.3 | 72.3 | 0.53 | -5.32 | -9.07 | -9.77 | -25.96 | -3.42 | 0/7 | 8.1 | -14340 | -2053 | 995863 |
| F2_bands {"W": 144, "mtype": "ema", "k": 1.5, "s": 2, "N": 12, "quiet": 1} | DEV | 72279 | 56.6 | 2.3 | -12.95 | -23.2 | -4.2 | 47.2 | 0.69 | -10.61 | -13.78 | -15.65 | -57.90 | -5.21 | 0/7 | 47.0 | -8593 | -2554 | 936103 |
| F3_flush {"m": 2, "q": 2, "d": 1, "K": 3, "b": 1, "c": 3, "N": 12} | DEV | 9710 | 7.6 | 16.7 | -13.89 | -8.7 | 17.1 | 66.4 | 0.65 | -10.57 | -14.23 | -15.31 | -50.02 | -7.73 | 0/7 | 10.8 | -7770 | -1786 | 137058 |
| F4_passive {"sp": ["brk", 48], "p": 0.5, "K": 1, "b": 1.5, "N": 12} | DEV | 71008 | 55.6 | 57.0 | -10.21 | -22.6 | -0.1 | 50.0 | 0.74 | -7.29 | -10.75 | -12.31 | -52.57 | -3.09 | 0/7 | 28.5 | -10403 | -2162 | 727498 |
| F5_grid {"a": 1, "e": 0.5, "c": 4, "N": 36} | DEV | 518783 | 406.3 | 12.7 | -8.34 | -51.9 | -0.5 | 48.9 | 0.57 | -4.46 | -8.40 | -8.60 | -29.62 | -3.95 | 0/7 | 11.4 | -37113 | -4094 | 4328819 |
| F6a_imbalance {"x": 0.5, "d": 1, "K": 3, "b": 1, "N": 12} | DEV | 6284 | 4.9 | 13.4 | -8.88 | -15.2 | 4.0 | 56.3 | 0.52 | -5.74 | -9.31 | -10.69 | -26.45 | -2.11 | 0/7 | 17.3 | -1002 | -451 | 56377 |
| F6b_lead {"x": 2.5, "d": 0.25, "K": 3, "b": 1, "N": 12} | DEV | 3400 | 2.7 | 48.4 | -11.70 | -6.9 | 7.6 | 56.3 | 0.61 | -8.59 | -12.15 | -13.53 | -40.39 | -4.93 | 0/7 | 21.6 | -2185 | -2033 | 40471 |
| F1_wick {"a": 1.5, "b": 0.5, "c": 2, "N": 6, "mode": "both"} | DEV | 250565 | 196.2 | 5.5 | -9.29 | -51.7 | 6.0 | 68.8 | 0.52 | -5.87 | -9.58 | -10.50 | -27.06 | -3.45 | 0/7 | 6.4 | -14652 | -2006 | 2328160 |
| F1_wick {"a": 1.5, "b": 0.5, "c": 3, "N": 6, "mode": "with"} | TEST | 83122 | 94.1 | 5.1 | -9.42 | -32.6 | 4.4 | 69.0 | 0.42 | -5.97 | -9.69 | -10.44 | -23.52 | -3.92 | 0/7 | 9.4 | -8146 | -1152 | 782965 |
| F2_bands {"W": 144, "mtype": "ema", "k": 1.5, "s": 2, "N": 12, "quiet": 1} | TEST | 48317 | 54.7 | 2.3 | -12.01 | -20.9 | -5.9 | 45.5 | 0.64 | -9.65 | -12.83 | -14.67 | -47.26 | -4.33 | 0/7 | 47.9 | -5185 | -1086 | 580432 |
| F3_flush {"m": 2, "q": 2, "d": 1, "K": 3, "b": 1, "c": 3, "N": 12} | TEST | 6750 | 7.6 | 18.0 | -13.39 | -9.4 | 12.0 | 65.5 | 0.56 | -10.09 | -13.74 | -14.86 | -39.95 | -7.16 | 0/7 | 12.0 | -3259 | -892 | 90806 |
| F4_passive {"sp": ["brk", 48], "p": 0.5, "K": 1, "b": 1.5, "N": 12} | TEST | 51228 | 58.0 | 52.8 | -10.74 | -24.7 | -4.4 | 48.9 | 0.65 | -7.84 | -11.29 | -12.92 | -41.46 | -3.49 | 0/7 | 28.1 | -5633 | -2197 | 550989 |
| F5_grid {"a": 1, "e": 0.5, "c": 4, "N": 36} | TEST | 359551 | 407.2 | 12.9 | -8.92 | -70.7 | -2.1 | 44.6 | 0.45 | -5.04 | -8.98 | -9.18 | -25.28 | -4.53 | 0/7 | 11.9 | -11994 | -2865 | 3207770 |
| F6a_imbalance {"x": 0.5, "d": 1, "K": 3, "b": 1, "N": 12} | TEST | 11222 | 12.7 | 14.4 | -10.07 | -25.6 | 4.1 | 55.9 | 0.44 | -6.96 | -10.51 | -11.94 | -25.59 | -3.22 | 0/7 | 18.0 | -777 | -302 | 113155 |
| F6b_lead {"x": 2.5, "d": 0.25, "K": 3, "b": 1, "N": 12} | TEST | 1917 | 2.2 | 44.2 | -10.30 | -6.1 | 5.4 | 57.1 | 0.52 | -7.17 | -10.74 | -12.12 | -29.90 | -3.54 | 0/7 | 20.4 | -954 | -279 | 19943 |
| F1_wick {"a": 1.5, "b": 0.5, "c": 2, "N": 6, "mode": "both"} | TEST | 173619 | 196.6 | 5.6 | -9.84 | -57.8 | 3.8 | 65.4 | 0.40 | -6.47 | -10.16 | -11.14 | -23.76 | -3.87 | 0/7 | 7.4 | -12573 | -1982 | 1709345 |

### Per pair (base, mean net bps)

| config | period | BTC | ETH | BNB | XRP | SOL | DOGE | ADA |
|---|---|---|---|---|---|---|---|---|
| F1_wick | DEV | -8.9 | -9.8 | -8.5 | -9.2 | -7.9 | -9.0 | -8.5 |
| F2_bands | DEV | -11.2 | -12.4 | -14.2 | -11.5 | -16.4 | -13.2 | -12.0 |
| F3_flush | DEV | -11.6 | -16.8 | -14.2 | -16.4 | -9.6 | -14.8 | -12.9 |
| F4_passive | DEV | -9.2 | -7.6 | -8.8 | -11.0 | -10.3 | -14.1 | -10.6 |
| F5_grid | DEV | -8.1 | -8.6 | -8.0 | -8.2 | -8.6 | -9.2 | -7.7 |
| F6a_imbalance | DEV | -9.9 | -9.6 | -9.2 | -7.1 | -7.5 | -8.6 | -9.1 |
| F6b_lead | DEV | n/a | -7.4 | -9.2 | -11.7 | -14.1 | -15.7 | -8.5 |
| F1_wick | DEV | -9.4 | -9.7 | -8.7 | -9.7 | -9.4 | -9.7 | -8.4 |
| F1_wick | TEST | -8.8 | -9.6 | -9.6 | -9.3 | -8.9 | -9.7 | -10.2 |
| F2_bands | TEST | -10.1 | -11.8 | -11.0 | -12.0 | -13.8 | -12.4 | -12.8 |
| F3_flush | TEST | -10.8 | -13.9 | -13.0 | -12.5 | -13.6 | -13.5 | -18.7 |
| F4_passive | TEST | -10.2 | -10.3 | -10.7 | -10.2 | -11.1 | -11.6 | -11.1 |
| F5_grid | TEST | -8.6 | -9.5 | -9.4 | -8.6 | -8.6 | -9.5 | -8.3 |
| F6a_imbalance | TEST | -9.8 | -11.4 | -10.5 | -11.6 | -9.7 | -8.5 | -9.7 |
| F6b_lead | TEST | n/a | -8.5 | -11.0 | -12.2 | -6.8 | -14.7 | -8.3 |
| F1_wick | TEST | -9.4 | -10.0 | -9.9 | -9.7 | -9.5 | -10.3 | -10.1 |

### Per calendar year (base, mean net bps)

| config | period | years |
|---|---|---|
| F1_wick | DEV | 2021: -6.67, 2022: -9.72, 2023: -9.6, 2024: -8.9 |
| F2_bands | DEV | 2021: -14.32, 2022: -12.81, 2023: -12.51, 2024: -11.45 |
| F3_flush | DEV | 2021: -14.32, 2022: -10.4, 2023: -14.95, 2024: -18.64 |
| F4_passive | DEV | 2021: -10.4, 2022: -9.41, 2023: -10.18, 2024: -11.33 |
| F5_grid | DEV | 2021: -7.46, 2022: -8.7, 2023: -8.59, 2024: -9.0 |
| F6a_imbalance | DEV | 2021: -5.98, 2022: -9.07, 2023: -9.05, 2024: -10.98 |
| F6b_lead | DEV | 2021: -13.66, 2022: -11.1, 2023: -10.79, 2024: -13.07 |
| F1_wick | DEV | 2021: -8.16, 2022: -10.07, 2023: -9.56, 2024: -9.38 |
| F1_wick | TEST | 2024: -8.76, 2025: -9.46, 2026: -9.72 |
| F2_bands | TEST | 2024: -12.87, 2025: -12.77, 2026: -10.72 |
| F3_flush | TEST | 2024: -10.11, 2025: -16.22, 2026: -12.47 |
| F4_passive | TEST | 2024: -11.31, 2025: -10.66, 2026: -10.45 |
| F5_grid | TEST | 2024: -8.81, 2025: -8.92, 2026: -8.99 |
| F6a_imbalance | TEST | 2024: -10.96, 2025: -9.83, 2026: -9.9 |
| F6b_lead | TEST | 2024: -12.26, 2025: -12.25, 2026: -7.13 |
| F1_wick | TEST | 2024: -9.68, 2025: -10.05, 2026: -9.72 |

### DEV only, generous fills (touch = 0 bps through, 0 bps maker, 4 bps taker) and gross

| config | trades | net | gross |
|---|---|---|---|
| F1_wick {"a": 1.5, "b": 0.5, "c": 3, "N": 6, "mode": "with"} | 123751 | -3.45 | -1.78 |
| F2_bands {"W": 144, "mtype": "ema", "k": 1.5, "s": 2, "N": 12, "quiet": 1} | 74163 | -9.42 | -4.10 |
| F3_flush {"m": 2, "q": 2, "d": 1, "K": 3, "b": 1, "c": 3, "N": 12} | 10175 | -8.38 | -5.73 |
| F4_passive {"sp": ["brk", 48], "p": 0.5, "K": 1, "b": 1.5, "N": 12} | 74264 | -5.87 | -1.79 |
| F5_grid {"a": 1, "e": 0.5, "c": 4, "N": 36} | 567406 | -2.43 | -1.99 |
| F6a_imbalance {"x": 0.5, "d": 1, "K": 3, "b": 1, "N": 12} | 7095 | -3.46 | -0.26 |
| F6b_lead {"x": 2.5, "d": 0.25, "K": 3, "b": 1, "N": 12} | 3584 | -6.98 | -3.52 |
| F1_wick {"a": 1.5, "b": 0.5, "c": 2, "N": 6, "mode": "both"} | 273146 | -4.01 | -1.86 |

## Decomposition of the best DEV config per family, by exit type (typ 0 = limit TP, 1 = stop, 2 = time exit, 3 = stop gap), net / gross bps

| family | exit | share % | trades | mean net | mean gross |
|---|---|---|---|---|---|
| F1_wick | 0 | 75.1 | 84689 | 13.2 | 17.2 |
| F1_wick | 1 | 14.5 | 16373 | -100.2 | -89.2 |
| F1_wick | 2 | 10.3 | 11618 | -38.3 | -30.6 |
| F1_wick | 3 | 0.1 | 154 | -158.3 | -152.3 |
| F2_bands | 0 | 17.2 | 12413 | 83.8 | 87.8 |
| F2_bands | 1 | 20.1 | 14498 | -124.8 | -113.8 |
| F2_bands | 2 | 62.6 | 45256 | -3.3 | 4.4 |
| F2_bands | 3 | 0.2 | 112 | -144.0 | -138.0 |
| F3_flush | 0 | 66.2 | 6431 | 38.9 | 42.9 |
| F3_flush | 1 | 28.2 | 2738 | -129.5 | -118.5 |
| F3_flush | 2 | 4.9 | 472 | -44.0 | -36.3 |
| F3_flush | 3 | 0.7 | 69 | -136.6 | -130.6 |
| F4_passive | 0 | 46.0 | 32649 | 62.0 | 66.0 |
| F4_passive | 1 | 34.0 | 24158 | -96.9 | -85.9 |
| F4_passive | 2 | 19.8 | 14080 | -27.9 | -20.1 |
| F4_passive | 3 | 0.2 | 121 | -140.7 | -134.7 |
| F5_grid | 0 | 94.3 | 489362 | -0.9 | 3.1 |
| F5_grid | 1 | 5.6 | 29151 | -131.1 | -120.1 |
| F5_grid | 2 | 0.0 | 1 | -45.8 | -37.8 |
| F5_grid | 3 | 0.1 | 269 | -182.0 | -176.0 |
| F6a_imbalance | 0 | 56.7 | 3565 | 16.8 | 20.8 |
| F6a_imbalance | 1 | 35.4 | 2227 | -47.4 | -36.4 |
| F6a_imbalance | 2 | 7.1 | 449 | -16.8 | -9.0 |
| F6a_imbalance | 3 | 0.7 | 43 | -61.9 | -55.9 |
| F6b_lead | 0 | 55.2 | 1876 | 33.2 | 37.2 |
| F6b_lead | 1 | 32.9 | 1118 | -79.2 | -68.2 |
| F6b_lead | 2 | 11.7 | 399 | -31.9 | -24.0 |
| F6b_lead | 3 | 0.2 | 7 | -115.4 | -109.4 |

## Count of configurations tried

594 on DEV (F1 270, F2 128, F3 48, F4 96, F5 32, F6a 12, F6b 8), 8 on TEST (once each), plus 8 DEV-only touch-fill diagnostics of those 8. Nothing else was tried; no grid was changed after seeing results.

## Leak checks (leak.py, extra.py)

Orders computed from 1-minute data truncated at the close of a random 5-minute bar equal those from the full series: 200 random DEV timestamps x 10 configs (all 7 generators, incl. trend-dependent and cross-pair) x 8 order fields = 16 000 comparisons, 0 mismatches; plus 200 timestamps chosen where trigger families actually had an order (4 configs x 50) x 6 fields = 1 200 comparisons, 0 mismatches. Engine causality: a decision at bar k only affects 1-minute bars after the next minute (unit-tested).

## Rule specification for configurations that pass TEST

None passed, so there is nothing to implement. Live-bot notes for a future attempt: it would need post-only (GTX) limit orders, a cancel/replace each 5-minute close (one-minute polling means the new order is live about one minute late), exit limit plus separate stop-market orders (as Algo orders as now), and handling of partial fills (not modelled here: this backtest fills whole orders).

## Files

lib.py (engine, costs, stats), fam.py (order generators), grids.py (declared grids), devrun.py, dev_*.csv, finalists.json, final.py, final_results.json, leak.py, leak.log, extra.py, dev_touchfill_diag.json, diag.py, diag_dev.json, t_engine.py, build.py, dl.py. Data: /tmp/claude-0/s/992696304241/scratchpad/research/data1m/.