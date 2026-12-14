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
