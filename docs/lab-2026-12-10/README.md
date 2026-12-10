# Lab study 2026-12-10: the live rules over six years

Trades from the bot's own lab (`MODE=lab LAB_MARKET=futures`, this branch) on
USDT perpetuals, 2020-12 to 2026-12, dumped with `LAB_TRADES_CSV`, then a
sizing simulation from 65 USDC toward 1000.

- `report.md`: fidelity audit of the lab against the live code, variants E
  (live until 2026-12-10: keep half), B (no keep rule) and A (trail only) on
  four and ten pairs, sizing tables.
- `keep_report.md`: the keep rule's share and threshold (grid and share sweep).
- `run.sh`, `runall.sh`, `krun.sh`, `krun2.sh`: how the lab was run (`SCRATCH`
  is a scratch directory; the binary is this branch built with Rust 1.85).
- `*.py`: the analysis (numpy, pandas, numba).

What was decided from it is in `CLAUDE.md` on master («What the lab showed»)
and in `deploy/hetzner/settings.env`.
