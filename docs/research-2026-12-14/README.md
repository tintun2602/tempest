# Strategy searches for 5-minute candles, 2026-12-14

The owner asked for new ideas for trading on a 5-minute window. Two Python
searches on six years of 5m and 1m candles, seven pairs, with a development
period (2021-01 to 2024-06) and a test period (2024-07 to 2026-11) that is run
once on frozen finalists; costs per side, funding where relevant, a leak check
on every signal family.

- `taker/report.md`: market orders, 1560 configurations in nine families
  (flush reversal with and without open interest, failed breakouts, impulse
  continuation, BTC lead-lag, order flow, time structure, volatility regime,
  cross-section, two own ideas). Best daily t 1.77 against a bar of 3: no
  finalists. The one lead (flush against the trend with an open-interest
  drop) got a single test look and failed (-46 bps a trade, t -1.17).
- `maker/report.md`: resting limit orders on 1-minute paths, 594
  configurations in seven families (wick catcher, bands, flush bids, passive
  entry, grid, two own ideas). All lose, also gross of all fees: the orders
  fill when the price is about to go further against them.

Together with the lab's own `docs/lab-2026-12-10/fivemin_report.md` and
`fast_strategies_report.md`: no 5-minute tactic has an edge for this account.
The `*.pkl` data files are not kept here.

- `broad/report.md`: slower families on the 41 USDC coins at 1h, funding charged
  (536 configurations: funding carry and extremes, cross-sectional momentum and
  reversal, residual versions, two own ideas). Three rules qualified in
  development; none passed the test (net > 0 with daily t >= 2). The one with a
  persistent sign: residual 7-day momentum, long the strongest and short the
  weakest coin, rebalanced every 8 hours: +48 bps a day of gross notional in
  development (t 3.4), +18 in the test (t 1.2; price part t 2.2, costs take
  half), worst test month -49 % at 1x gross. Not established; worth a forward
  test on paper.
