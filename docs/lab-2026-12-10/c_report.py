"""Builds cout/cadence_report.md. Numbers in the text come from c_D.pkl / c_res.pkl / the table fragments."""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
D=pd.read_pickle('cout/c_D.pkl'); RES=pd.read_pickle('cout/c_res.pkl')
def tot(l): return D[l][0].R.sum()
def avg(l): return D[l][0].R.mean()
def pf(l):
    R=D[l][0].R; return R[R>0].sum()/-R[R<0].sum()
def c(l,f,H,pool='all',slip=0.0):
    r=RES[(l,f,pool,slip)][H]; return f"{100*r['P']:.0f}/{100*r['R']:.0f}"
def cm(l,f,H,pool='all'):
    r=RES[(l,f,pool,0.0)][H]; return f"{100*r['P']:.0f}/{100*r['R']:.0f} (median {r['med']:.0f})"
def hold(l): return D[l][0].hold_h.median()
C1=open('cout/C1.md').read().splitlines(); C4=open('cout/C4.md').read().splitlines()
def c1(label,col):
    for l in C1:
        p=[x.strip() for x in l.split('|')]
        if len(p)>12 and p[1]==label: return p[col]
def c4(f,a,b,H):
    for l in C4:
        p=[x.strip() for x in l.split('|')]
        if len(p)>7 and p[1]==f and p[2]==a and p[3]==b and p[4]==H: return p[5],p[7]
W=[]; w=W.append
B3='B f=0.30 '; B2='B f=0.20 '
w('# Stop cadence study: what the live 5-minute cadence gives (branch `lab-trades`, 2026-12-14)\n')
w('## Summary (numbers from the scripts; no recommendation beyond the tables)\n')
w(f"1. **Setup.** 7 pairs, k=1.5, the five windows of the stop study, live rules at LEVERAGE 2. Modes: M0 4h bars; M1 1h path; M2/M3 1h path with the ratchet at the 4h close; M4 5m path (live today); M5/M6 5m path with the ratchet at the 4h close (M6 also the add's stop at the 4h close). R = units of the first fill's risk. M0 and M1 reproduce the earlier `S_*` and `HS_*` runs exactly (trade lists and add logs, section 0).")
w(f"2. **Base rules (A, no pyramid):** M0 {tot('A M0'):+.1f} R, avg {avg('A M0'):+.3f}, PF {pf('A M0'):.2f}, 24 m at f=0.30 {c('A M0',0.30,24)}, at f=0.20 {c('A M0',0.20,24)}. M4 (live cadence) {tot('A M4'):+.1f} R, avg {avg('A M4'):+.3f}, PF {pf('A M4'):.2f}, 24 m {c('A M4',0.30,24)} (f=0.30) and {c('A M4',0.20,24)} (f=0.20); M1 (1h) {tot('A M1'):+.1f} R. Best: M0 = M2 = M5, with M4 about {tot('A M0')-tot('A M4'):.0f} R lower.")
w(f"3. **Question 2 for the base rules: the 4h result is not an artefact.** A M5 (5m path, ratchet at the 4h close) gives {len(D['A M5'][0])} trades and {tot('A M5'):+.1f} R, the same trades as M0 ({len(D['A M0'][0])}, {tot('A M0'):+.1f}); the account cells are equal ({c('A M5',0.30,24)} against {c('A M0',0.30,24)} at f=0.30). With the stop level fixed inside the bar, resolving the order at 5 minutes cannot change whether it is hit. The whole difference to M4 comes from moving break-even/keep/trail inside the bar (live cadence), not from the path.")
w(f"4. **Pyramid (B), live reference f=0.30:** M0 {tot(B3+'M0'):+.1f} R, 12 m {c(B3+'M0',0.30,12)}, 24 m {c(B3+'M0',0.30,24)}. M4 (live today) {tot(B3+'M4'):+.1f} R, 12 m {c(B3+'M4',0.30,12)}, 24 m {c(B3+'M4',0.30,24)}. M1 {tot(B3+'M1'):+.1f} R ({c(B3+'M1',0.30,12)}, {c(B3+'M1',0.30,24)}). At f=0.20: M0 24 m {c(B2+'M0',0.20,24)}, M4 {c(B2+'M4',0.20,24)}.")
w(f"5. **Ordering of the pyramid rows by total R (f=0.30):** M0 {tot(B3+'M0'):+.1f} > M6 {tot(B3+'M6'):+.1f} > M3 {tot(B3+'M3'):+.1f} > M1 {tot(B3+'M1'):+.1f} > M2 {tot(B3+'M2'):+.1f} > M5 {tot(B3+'M5'):+.1f} > M4 {tot(B3+'M4'):+.1f}. At live cadence (M4) the pyramid has LESS total R than no pyramid ({tot(B3+'M4'):+.1f} against {tot('A M4'):+.1f}); at 4h (M0) it has {tot(B3+'M0')-tot('A M0'):+.1f} R more.")
w(f"6. **Question 2 for the pyramid: the 4h result does not survive the 5m path, except in one reading.** M5 (ratchet at 4h close, add's stop acts at once) {tot(B3+'M5'):+.1f} R, 24 m {c(B3+'M5',0.30,24)}: the same as M4. Only M6 (the add's stop ALSO waits for the 4h close) gets near M0: {tot(B3+'M6'):+.1f} R, 12 m {c(B3+'M6',0.30,12)}, 24 m {c(B3+'M6',0.30,24)}; f=0.20 24 m {c(B2+'M6',0.20,24)} against M0 {c(B2+'M0',0.20,24)}. M6 is not what the live bot does: it leaves the add unprotected by the new stop until the bar closes.")
w(f"7. **Why:** share of adds whose trade ends by a stop within 1 / 4 / 24 h after the add (f=0.30): M0 {c1(B3+'M0',11)} (4h bars cannot resolve under 4 h), M1 {c1(B3+'M1',11)}, M4 {c1(B3+'M4',11)}, M6 {c1(B3+'M6',11)} (C1). The pyramid's M0 gain depends on the add's stop not acting inside the bar in which the add is made.")
w(f"8. **Slippage 0.10 % on stop exits (C3, f=0.30, 24 m):** A M0 {c('A M0',0.30,24,slip=0.001)}, A M4 {c('A M4',0.30,24,slip=0.001)}; B M0 {c(B3+'M0',0.30,24,slip=0.001)}, B M4 {c(B3+'M4',0.30,24,slip=0.001)}, B M6 {c(B3+'M6',0.30,24,slip=0.001)}.")
w(f"9. **History uncertainty (C4, 24 m, f=0.30; goal | ruin, points):** B M4 minus A M4 {c4('0.30','B f=0.30 M4','A M4','24 m')[0]} | {c4('0.30','B f=0.30 M4','A M4','24 m')[1]}; A M5 minus A M4 {c4('0.30','A M5','A M4','24 m')[0]} | {c4('0.30','A M5','A M4','24 m')[1]}; B M6 minus B M4 {c4('0.30','B f=0.30 M6','B f=0.30 M4','24 m')[0]} | {c4('0.30','B f=0.30 M6','B f=0.30 M4','24 m')[1]}; B M5 minus B M4 {c4('0.30','B f=0.30 M5','B f=0.30 M4','24 m')[0]}. Intervals are wide; the full table has 12 m and f=0.20.")
w("10. **Caveats:** the 5m rows resolve the path on candle extremes with the rule 'the stop wins when one candle touches both a stop and a favourable level', the live bot polls the mark every 5 minutes and also trails in steps of at least 0.1 ATR (not modelled); adds are filled at the add level (or the candle open) not at the mark of the poll; 5m data has gaps (SOL and XRP, 1440 candles each in the 2020-12 window); caps are per slot; the lab runs at LEVERAGE 2; k, f and X are not re-chosen here but were chosen on the same history.")
w('\n---\n')
w('## 0. Code, verification and data\n')
w("* **Flags (lab only; all unset = today's outputs):** `LAB_STOP_INTERVAL=1h|15m|5m` (alias `LAB_STOP_HOURLY=1` = `1h`): candles on which the path inside each 4h signal bar is resolved; `LAB_RATCHET=path|bar`; `LAB_ADD_STOP=now|bar`; `LAB_NOW_MS=<epoch ms>` (freezes the clock the window is counted back from, see below). 5m klines come from data.binance.vision (USDT perps, monthly archives) through the existing archive loader and cache in `SIM/cache`.")
w("* **What happens inside one path candle**, in this order, for each open position (`simulate`, lab.rs): (1) exit test against the stop as it stood BEFORE the candle (the stop wins if the candle touches both the stop and anything favourable; a candle that opens through the stop fills at its open); partial take-profit as before; (2) if not stopped, the best price is updated with the candle's extreme (`best`); (3) ratchet: **path** sets the stop-driving extreme to `best` and applies break-even and the ladder at once, so break-even/keep/trail act from the NEXT candle; **bar** does this only on the last path candle of the 4h bar (from the best price since the last move), so the stop level is constant inside the bar; (4) add trigger test on this candle (its high/low reached the add level; filled at the level or the candle open; one add per candle; the S1 stop **now** applies from the next candle, **bar** keeps the old stop until the end of the bar's last candle, including an add made in that candle); (5) signal exits, entries, the daily-RSI lock and funding stay on the 4h bar close.")
w("* **Consequence for 5m against 4h.** The initial stop and the exit tests are on the path in every mode. A 4h bar that touches both the stop and a favourable level counts as stopped (stop wins), although the order inside the bar may have been favourable first. At 5m the same rule only applies within a 5-minute candle, so with ratchet=path a break-even/keep/trail move can take effect before the later touch of the new stop; with ratchet=bar the stop cannot move inside the bar and the 5m path gives the same exits as the 4h bar (checked: A M2 = A M5 = M0 in trades and total R). For adds, the 4h lab only tests the add bar's range against the OLD stop; with the path resolved, an add and the pullback that stops its new stop can happen in the same bar.")
w("* **Clock fix.** The window start (and with it the first 4h bar and the first trades of a window) moves with the time of day, because the lab counts back from the current wall clock. A fresh run at 16:xx UTC gave 242 instead of 243 trades in the 2020-12 window against the earlier 15:xx runs. I added `LAB_NOW_MS` and ran every cadence row with `LAB_NOW_MS=1797260400000` (2026-12-14T15:00:00Z, same 4h grid cell as the earlier runs). This also means the earlier studies are reproducible only inside the same 4h cell of the day; no earlier number is affected.")
w('* **Verification: M0 and M1 against the earlier runs (rows `breakout`, 7 pairs, five windows):**\n')
w(open('cout/verify.md').read())
w("* **Data:** 5m candles loaded per pair: 210,240 in each 730-day window and 28,800 in each 100-day window, as expected (730 x 288, 100 x 288), except SOLUSDT and XRPUSDT in the `LAB_END_DAYS_AGO=1464` window (2020-12 to 2022-12): 208,800 loaded, 1,440 (5 days) missing for each. In a 4h bar with no 5m candles the lab falls back to the bar itself; a bar with some candles uses those. Counts are in the `.log` files (`path candles loaded`). Download of the 238 monthly 5m files took about 2 minutes per window and pair set; runs are then 5-10 s.")
w("* **Tests and lint (worktree, Rust 1.85):** `cargo +1.85 test --release`: 353 passed, 0 failed, 1 ignored (as before). `cargo +1.85 clippy --all-targets`: the same 3 warnings as before, none new. No new unit tests were added.")
w("* **Not verified:** the live bot's behaviour itself; trail steps of at least 0.1 ATR; fills at the poll's mark; intra-candle order inside a 5m candle; funding/liquidation at 30x; 1m data. The add's stop is also not checked for the case where an add happens on the last candle of the bar under `LAB_ADD_STOP=bar` (it is applied at once, by construction).\n")
for f in ('C1.md','C2.md','C3.md','C4.md'): w(open(f'cout/{f}').read()); w('')
w('## Main account table (pool all, f=0.20 and f=0.30, P(goal) / P(ruin), median end equity)\n')
w('| row | f | 12 m | 24 m |'); w('|---|---|---|---|')
for l,(d,a,n,f,m) in D.items():
    for ff in ((0.20,0.30) if n==0 else (f,)):
        w(f"| {l} | {ff:.2f} | {cm(l,ff,12)} | {cm(l,ff,24)} |")
w('\n## Files\n')
w('* Report `docs/lab-2026-12-10/cadence_report.md`; scripts `c_run.sh`, `c_runjobs.py`, `c_an.py`, `c_dbl.py`, `c_verify.py`, `c_report.py` (reuse `s_lib.py`, `sload.py`, `simlib54.py`); data in `SIM/cout/` (`SIM` = `/tmp/claude-0/s/992696304241/scratchpad/labsim`, not committed).')
open('cout/cadence_report.md','w').write('\n'.join(W)+'\n'); print('written')
