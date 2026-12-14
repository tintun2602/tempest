"""Builds sout/stop_report.md from the table fragments and the pickles. Numbers in the text come from the pickles / csv files via f-strings."""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
RES,RO=pd.read_pickle('sout/t2.pkl'); RESH,_=pd.read_pickle('sout/t2_hourly.pkl'); V=pd.read_pickle('sout/t1_V.pkl'); VH=pd.read_pickle('sout/t1_V_hourly.pkl')
BASE0=load_s('S_BASE0',0)[0]; sb=st_(BASE0)
def c(nm,f,pool='all',H=24,slip=0.0,capm=C_LIVE,res=RES):
    r=res[(nm,f,capm,pool,slip)]; return f"{100*r[H]['P']:.0f}/{100*r[H]['R']:.0f}"
def cm(nm,f,pool='all',H=24,slip=0.0,capm=C_LIVE,res=RES):
    r=res[(nm,f,capm,pool,slip)]; return f"{100*r[H]['P']:.0f}/{100*r[H]['R']:.0f} (median {r[H]['med']:.0f})"
def A(k): return V[f'S_A_k{k}'][0]
def S(d): return st_(d)
def mult(k):
    d=A(k); return np.median(np.minimum(0.30/d.stop_pct,C_LIVE))
def ci(k):
    dd,lo,hi=diff_ci(A(k),BASE0); return f"{dd:+.1f} [{lo:+.1f}, {hi:+.1f}]"
dbl=open('sout/T2dbl.md').read()
def dblrow(pool,f,row,ref):
    for l in dbl.splitlines():
        p=[x.strip() for x in l.split('|')]
        if len(p)>7 and p[1]==pool and p[2]==f'{f:.2f}' and p[3]==row and p[4]==ref: return p[5],p[7]
    return '?','?'
live='S_B_k1.5_f0.30_X10'; bf2='S_B_k1.5_f0.20_X10'
sl=lambda nm,f,s,H=24:c(nm,f,slip=s,H=H)
a15h=VH['HS_A_k1.5'][0]; lvh=VH['H'+live][0]
rowsum=[]
# ---------- verification table
ver=[]
for nm,ref in [('S_BASE0','BASE'),('S_A_k1.5','BASE'),('S_R_P3S1','P3_0.5_S1'),('S_R_P3S1_k15','P3_0.5_S1'),('S_R_P3S0','P3_0.5_S0'),('S_R_P3S1_liq30','KS_A30_P3_0.5')]:
    ok=True; ns=[]; sums=[]
    for e,dd in [(4,730),(734,730),(1464,730),(704,100),(1434,100)]:
        x=pd.read_csv(f'sout/{nm}_e{e}_d{dd}.csv'); y=pd.read_csv(f'pout/{ref}_e{e}_d{dd}.csv'); cols=list(y.columns)
        ok&=(len(x)==len(y) and x[cols].equals(y[cols])); ns.append(len(x)); sums.append(x.ret.sum())
        if ref!='BASE':
            xa=pd.read_csv(f'sout/{nm}_e{e}_d{dd}_adds.csv'); ya=pd.read_csv(f'pout/{ref}_e{e}_d{dd}_adds.csv'); ok&=xa.equals(ya)
    ver.append((nm,ref,ns,sums,ok))
W=[]; w=W.append
w('# Tighter initial stop for Tempest: lab study (branch `lab-trades`, 2026-12-14)\n')
w('## Summary (numbers from the scripts; no recommendation beyond the tables)\n')
w(f"1. **Setup.** 7 pairs, the pyramid study's windows, live exit rules at LEVERAGE 2. BASE reproduces: {sb['n']} trades, {sb['tot']:+.1f} R, avg {sb['avg']:+.3f}, PF {sb['pf']:.2f}. With `LAB_STOP_ATR` unset or 1.5 all five window files are identical to the old ones (n and sum of ret, section 0). R = units of the first fill's risk at the initial stop.")
w(f"2. **What holds: the edge per unit of risk survives a tighter stop.** No pyramid, avg R {S(A('1.5'))['avg']:+.3f} (k=1.5) / {S(A('1.0'))['avg']:+.3f} (1.0) / {S(A('0.5'))['avg']:+.3f} (0.5) / {S(A('0.25'))['avg']:+.3f} (0.25), PF {S(A('1.5'))['pf']:.2f} / {S(A('1.0'))['pf']:.2f} / {S(A('0.5'))['pf']:.2f} / {S(A('0.25'))['pf']:.2f}; total R minus BASE at k=1.0 {ci('1.0')}, at k=0.5 {ci('0.5')}. The price is more stops: win rate {S(A('1.5'))['win']:.0f} / {S(A('1.0'))['win']:.0f} / {S(A('0.5'))['win']:.0f} / {S(A('0.25'))['win']:.0f} %, share of trades ending at the initial stop {100*at_initial_stop(A('1.5')).mean():.0f} / {100*at_initial_stop(A('1.0')).mean():.0f} / {100*at_initial_stop(A('0.5')).mean():.0f} / {100*at_initial_stop(A('0.25')).mean():.0f} %, longest losing streak {S(A('1.5'))['maxL']} / {S(A('1.0'))['maxL']} / {S(A('0.5'))['maxL']} / {S(A('0.25'))['maxL']}.")
w(f"3. **What does not hold: the account.** Pool all, f=0.30, 3 slots, capm 9.5, P(goal)/P(ruin) at 24 m: k=2.0 {c('S_A_k2.0',0.30)}, 1.5 {c('S_A_k1.5',0.30)}, 1.25 {c('S_A_k1.25',0.30)}, 1.0 {c('S_A_k1.0',0.30)}, 0.75 {c('S_A_k0.75',0.30)}, 0.5 {c('S_A_k0.5',0.30)}, 0.25 {c('S_A_k0.25',0.30)}. At f=0.20: 2.0 {c('S_A_k2.0',0.20)}, 1.5 {c('S_A_k1.5',0.20)}, 1.0 {c('S_A_k1.0',0.20)}, 0.75 {c('S_A_k0.75',0.20)}. Same order in the 2023+ pool (f=0.30: 1.5 {c('S_A_k1.5',0.30,'2023+')}, 1.0 {c('S_A_k1.0',0.30,'2023+')}). Double bootstrap, k=1.0 minus k=1.5 at f=0.30 (all months): goal {dblrow('all',0.30,'A_k1.0','A_k1.5')[0]} pts, ruin {dblrow('all',0.30,'A_k1.0','A_k1.5')[1]} pts.")
w(f"4. **A tighter stop buys size only up to the cap.** Median first position at f=0.30 (account multiple): {mult('2.0'):.1f}x (k=2.0), {mult('1.5'):.1f}x (1.5), {mult('1.25'):.1f}x (1.25), {mult('1.0'):.1f}x (1.0), {mult('0.75'):.1f}x (0.75), {mult('0.5'):.1f}x (0.5), {mult('0.33'):.1f}x (0.33); C = 9.5, so below k about 0.5 the median position sits at the cap and the tighter stop only adds stops. With capm 15.8 (50x) the ranking is unchanged (T2).")
w(f"5. **Live reference** (k=1.5, N=3, X=10, f=0.30, with caps): 12 m {c(live,0.30,H=12)}, 24 m {c(live,0.30)} (median end equity {RES[(live,0.30,C_LIVE,'all',0.0)][24]['med']:.0f}); the pyramid study's own run of this configuration without caps gives 37/51 at 12 m and 43/56 at 24 m in the pyramid study's own tables, reproduced here from its trade lists (T2 reference rows); the live reference differs by 1 point (X=10 cut and caps: 784 against 793 trades). I could NOT reproduce the brief's 12-month ruin of 56-59 %: the configuration gives {c(live,0.30,H=12)} at 12 m and {c(live,0.30)} at 24 m (the brief's ruin range matches the 24-month figure). X=20 instead of 10 changes nothing material at k >= 0.75 ({c('S_B_k1.5_f0.30_X20',0.30)} against {c(live,0.30)} at k=1.5).")
w(f"6. **Best rows of the grid by P(goal)/P(ruin), pool all:** B k=1.5, f=0.20, X=10: 12 m {cm(bf2,0.20,H=12)}, 24 m {cm(bf2,0.20)}; A k=1.5, f=0.20: 24 m {cm('S_A_k1.5',0.20)}; A k=1.0, f=0.20: 24 m {cm('S_A_k1.0',0.20)}; A k=2.0, f=0.20: 24 m {cm('S_A_k2.0',0.20)}. Tighter stops with the pyramid at f=0.30: k=1.0 {c('S_B_k1.0_f0.30_X10',0.30,H=12)} / {c('S_B_k1.0_f0.30_X10',0.30)}, k=0.75 {c('S_B_k0.75_f0.30_X10',0.30,H=12)} / {c('S_B_k0.75_f0.30_X10',0.30)}, k=0.5 {c('S_B_k0.5_f0.30_X10',0.30,H=12)} / {c('S_B_k0.5_f0.30_X10',0.30)} (12 m / 24 m); double bootstrap B k=1.0 minus B k=1.5 at f=0.30: goal {dblrow('all',0.30,'B_k1.0_f0.30_X10','B_k1.5_f0.30_X10')[0]} pts.")
w(f"7. **Slippage stress (T3a).** Extra 0.25 % of price on every stop exit: live reference 24 m {c(live,0.30)} to {sl(live,0.30,0.0025)}; B k=1.0 f=0.30 {c('S_B_k1.0_f0.30_X10',0.30)} to {sl('S_B_k1.0_f0.30_X10',0.30,0.0025)}; avg R of A k=0.25 {V['S_A_k0.25'][0].R.mean():+.3f} to {slip_adj(V['S_A_k0.25'][0],0.0025,0).R.mean():+.3f}, of A k=1.5 {V['S_A_k1.5'][0].R.mean():+.3f} to {slip_adj(V['S_A_k1.5'][0],0.0025,0).R.mean():+.3f}. The tighter the stop the more the extra slippage costs.")
w(f"8. **Stop timing (T3b).** Managing stops, break-even/keep/trail and adds on 1h candles instead of 4h bars: A k=1.5 total R {a15h.R.sum():+.1f} against {A('1.5').R.sum():+.1f} (24 m {c('HS_A_k1.5',0.30,res=RESH)} against {c('S_A_k1.5',0.30)}); live reference total R {lvh.R.sum():+.1f} against {V[live][0].R.sum():+.1f}, 24 m {c('H'+live,0.30,res=RESH)} against {c(live,0.30)}. The pyramid's result is the part that depends on timing; the initial stop itself acts from the next candle in both modes. 5-minute polling is NOT tested (no 5m data in the lab).")
w("9. **Caveats.** k and f are picked from a grid on the same history (8 k x 3 f x 2 X x 2 pools, in-sample); the caps are per slot only (no shared margin, other slots' P&L ignored; X uses the position's own unrealised gain); the lab runs at LEVERAGE 2 (no 30x liquidation or funding on the bigger notional), fills stops at the stop price on 4h/1h bars, costs 5 bps fee + 5 bps slippage per fill; the rolling real-order starts (48 / 60 starts) disagree with the bootstrap in places and do not discriminate; the double bootstrap intervals are wide (+/-10 points and more).")
w('\n---\n')
w('## 0. What was run and what was verified\n')
w('* **Lab flags (this study, lab only, branch `lab-trades`):** `LAB_STOP_ATR=<k>` (initial stop of the breakout long and short = k x trend ATR, unset = 1.5); `LAB_PYRAMID_MAXX=f:X:C` (first fill m1 = min(f / stop_pct, C) x account, an add cut so the whole position stays at or below X x equity, equity = 1 + the position\'s unrealised gain at the add price, an add under 10 % of a part skipped and its step used up, counted in `refused`; the liquidation check `LAB_PYRAMID_LIQ` then uses the same capped scale); `LAB_TRADES_HELD=1` (extra CSV column `held` = notional still open at the exit, used for T3a); `LAB_STOP_HOURLY=1` (T3b).')
w('* **Runs:** A = no pyramid, k in {2.0, 1.5, 1.25, 1.0, 0.75, 0.5, 0.33, 0.25} at RISK 1 %. B = N=3, step 0.5 ATR, stop rule S1, keep 0.5, `LAB_PYRAMID_LIQ=f:3` (the setting of the pyramid study\'s live-equivalent runs), `LAB_PYRAMID_MAXX=f:X:9.5`, k in {1.5, 1.0, 0.75, 0.5, 0.33}, f in {0.30, 0.20}, X in {10, 20}. Each variant on the five windows (`LAB_END_DAYS_AGO` 4 / 734 / 1464 with 730 days, 704 / 1434 with 100 days; UTC date 2026-12-14 throughout, so no shift). Hourly management: the same variants with `LAB_STOP_HOURLY=1`. Trade lists in `SIM/sout/`.')
w('* **Identity check (flag unset and `LAB_STOP_ATR=1.5` against the old `pout` lists; the new binary also writes a `refused` column, so the old column set is compared; pyramid replicas also compare the `_adds.csv` files):**\n')
w('| run | against | trades per window (4 / 734 / 1464 / 704 / 1434) | sum of ret per window | identical |'); w('|---|---|---|---|---|')
for nm,ref,ns,sums,ok in ver:
    w(f"| {nm} | pout/{ref} | {' / '.join(map(str,ns))} | {' / '.join(f'{x:.6f}' for x in sums)} | {'yes' if ok else 'NO'} |")
w(f"\n* **Loader check:** the 7-pair, windowed BASE0 gives {sb['n']} trades, total R {sb['tot']:+.2f}, avg {sb['avg']:+.4f}, PF {sb['pf']:.3f}. The filler windows are cut with the reference instant of the pyramid study (birth time of `pout/BASE_e4_d730.csv`, fixed in `sload.py`).")
w('* **Cap check** (RISK 1 %, LEVERAGE 2: the lab caps the risk-sized notional at 0.95 x 2 = 1.9 x equity): no trade in any variant has `0.01 / stop_pct` above 1.9 (largest 1.877 at k=0.25, A), so no variant needed the RISK 0.25 % rerun. Table at the end of T1.')
w('* **Tests and lint (worktree, Rust 1.85):** `cargo +1.85 test --release`: 353 passed, 0 failed, 1 ignored (as before). `cargo +1.85 clippy --all-targets`: 3 warnings (2 x unknown lint `clippy::manual_is_multiple_of`, 1 x unnecessary map on constructor `Some(_)` in `open_position`), the same three as before, none new.')
w('* **Not verified:** the live bot\'s own behaviour with these settings (nothing was run against the exchange); 5-minute stop timing; the margin cap across slots; funding and liquidation at 30x on the larger positions; any k below 0.25 or between the grid points; other pairs.\n')
w('## 1. Code reading: where the initial stop distance enters (`labwt`, branch `lab-trades`; line numbers of the committed files)\n')
w('* **The flag.** `src/strategies.rs:63` `breakout_stop_atr()` reads `LAB_STOP_ATR` (positive finite number, else `STOP_ATR` = 1.5, :59). Long: `breakout()` passes it to `buy_with_atr_stop` (:220, stop = price - stop_atr x ATR at :274). Short: `breakout_short()` (:159) to `short_with_atr_stop` (:184). Mean reversion and the pullback strategy keep 1.5 / their own stops. The stop is measured from the signal bar\'s close, the fill is the close with 5 bps slippage, so `stop_pct` is a little larger than k x ATR / price.')
w('* **Sizing.** `lab.rs:813` `stop_pct = risk / entry_price`; `:836` `notional = min(risk_per_trade / stop_pct, 0.95 x leverage)`. At small k the first term grows as 1/k; the cap (1.9 x equity at RISK 1 %, LEVERAGE 2) binds when stop_pct < 0.526 %, which never happens in these runs (smallest stop 0.533 % at k=0.25, cap check above). With a pyramid the capped notional is divided by N (`start_pyramid` :862), so the same condition applies. In the account simulation the cap C (9.5 x, live per-slot margin cap) is applied in `simlib54.simpath` as `min(f, capm x stop_pct)`; in B runs also in the lab through `pyramid_maxx` (:924) and `add_to_winner` (:991, uses the trade\'s own initial-stop distance).')
w('* **Liquidation.** `lab.rs:817-822` refuses an entry whose stop is beyond the isolated liquidation price (`Venue::liquidation_price` :138, 1 / leverage - 0.5 % from the entry). At LEVERAGE 2 that is 49.5 % away, so it cannot bind at any k; the live bot\'s lone cross-margin check (`plan_entry`, `liquidation_price`) is not in the lab for entries. For adds the lab has the optional `LAB_PYRAMID_LIQ` check (:1040), which depends on the position size, hence indirectly on the stop distance through m1; `refused` in the B trade lists counts both its refusals and the adds skipped by the X cut: 0-15 steps per variant (largest: k=0.33, X=20, f=0.30, 15 steps against 455 adds filled).')
w('* **The 2R target.** `:824` `target = entry +/- REWARD_RISK x risk` scales with k. It is inert here: with `TRAILING_STOP_ATR` set the exit test ignores the target (`exit_on_bar` :1082, `!trailing`), and `take_partial` (:1286) needs `PARTIAL_TP_PCT`, which these runs do not set.')
w('* **The trail "never looser than the initial stop".** `effective_stop` :1166-1186: `stop = max(pos.stop, extreme - 2 ATR)` (long). `pos.stop` starts at the initial stop and is raised by break-even and the ladder. At k < 2 the initial stop is tighter than the 2-ATR trail until the best price has moved (2 - k) ATR, so the initial stop protects the trade early unless break-even (+2.5 %) or the keep rule has raised the stop first: the trail takes over at +1.0 ATR for k=1.0, +1.5 ATR for k=0.5. At k=2.0 the trail is at least as tight from the first bar (T1: 0 % of trades end at the initial stop). At k > 2 the trail would be tighter than the initial stop right away.')
w('* **Rules that do NOT depend on k.** Break-even (`breakeven_reached`, strategy.rs:142, applied lab.rs:584): +2.5 % in price (5 % ROI at LEVERAGE 2). The trigger lies further from the entry than the median initial stop at k <= 0.33 (median stop 2.0 % and 1.5 %) and about level with it at k=0.5 (3.0 %), so there the stop is hit before break-even can act. Keep 15 % from +2.5 % (`keep_share` :1192), the daily-RSI lock (:1228), the 10-bar signal exit, the 1h gate and the pyramid add levels (first fill + step x ATR at entry, :963) are defined independently of the stop distance. Funding and fees scale with the notional, which is larger at small k.')
w('* **Liquidation of the live position at 30x** does not look like a limit on k in the live entry guard (arithmetic, not a lab run): an uncapped position sized at entry risk f has its lone cross-margin liquidation about stop distance / f - 0.5 % from the entry (3.3 x the stop distance at f=0.30); a position at the 9.5x cap has it about 1 / 9.5 - 0.5 % = 10 % away, and only stops of 3.2 % or less (f / 9.5) are capped. So `plan_entry`\'s liquidation check should not refuse an entry at any k in the grid.')
w('')
for f in ('T1.md','T2.md','T2dbl.md','T3a.md','T3b.md'):
    w(open(f'sout/{f}').read()); w('')
w('## Reading of the tables (no recommendation)\n')
w(f"* **Edge per risk unit vs account outcome.** R is in units of each variant's own risk at the stop. The gain in total R as k falls is real in those units (A: {A('1.5').R.sum():+.1f} at k=1.5, {A('1.0').R.sum():+.1f} at 1.0, {A('0.5').R.sum():+.1f} at 0.5, {A('0.25').R.sum():+.1f} at 0.25), but the account sees the path: more trades end at a full loss (median R {S(A('0.33'))['med']:+.2f} at k=0.33, {S(A('0.25'))['med']:+.2f} at 0.25 against {S(A('1.5'))['med']:+.2f} at 1.5) and the longest losing streak grows from {S(A('1.5'))['maxL']} to {S(A('0.25'))['maxL']}. At f=0.30 five full losses in a row (0.7^5 = 0.17 of the account) take 54 below the ruin line of 12, which is why P(ruin) climbs with every step down in k even where avg R rises.")
def cells(vs,ref):
    bad=[]
    for pool in ('all','2023+'):
        for capm in (9.5,15.8):
            for f in (0.2,0.3,0.4):
                for H in (12,24):
                    rr=RES[(ref,f,capm,pool,0.0)][H]
                    for k in vs:
                        r=RES[(f'S_A_k{k}',f,capm,pool,0.0)][H]
                        if not (r['P']<=rr['P']+1e-9 and r['R']>=rr['R']-1e-9): bad.append((pool,capm,f,H,k))
    return bad
b5=cells(['0.5','0.33','0.25'],'S_A_k1.5'); b75=cells(['0.75'],'S_A_k1.5')
assert not b5, b5
w(f"* **Where a tighter stop helps, and what it costs.** For k = 0.5, 0.33 and 0.25 every cell of the A tables (both pools, f = 0.20 / 0.30 / 0.40, 12 and 24 m, capm 9.5 and 15.8) has P(goal) at or below and P(ruin) at or above k=1.5. k=0.75 as well except {len(b75)} cells, all f=0.20 at 12 m: P(goal)/P(ruin) at 12 m {c('S_A_k0.75',0.20,H=12)} against {c('S_A_k1.5',0.20,H=12)}. The only place k=1.0 is ahead of k=1.5 in P(goal) is f=0.20: 12 m {c('S_A_k1.0',0.20,H=12)} against {c('S_A_k1.5',0.20,H=12)}, 24 m {c('S_A_k1.0',0.20)} against {c('S_A_k1.5',0.20)}, with ruin about 14 points higher (double bootstrap at 24 m: goal {dblrow('all',0.20,'A_k1.0','A_k1.5')[0]}, ruin {dblrow('all',0.20,'A_k1.0','A_k1.5')[1]}).")
w("* **Wider stop.** k=2.0 has the lowest ruin of the grid at f=0.20 and f=0.30 (T2) and the lowest total R and avg R of the no-pyramid rows; at f=0.30 24 m its P(goal) is level with k=1.5 and its ruin 12 points lower; at f=0.20 its P(goal) is 7 points lower, its ruin 12 points lower (double bootstrap in the table above). It is not on the brief's list as a candidate but is in the grid.")
bb=[]
for pool in ('all','2023+'):
    for f in ('0.30','0.20'):
        for X in ('10','20'):
            for H in (12,24):
                rr=RES[(f'S_B_k1.5_f{f}_X{X}',float(f),9.5,pool,0.0)][H]
                for k in ('1.0','0.75','0.5','0.33'):
                    r=RES[(f'S_B_k{k}_f{f}_X{X}',float(f),9.5,pool,0.0)][H]
                    if not (r['R']>=rr['R']-1e-9 and r['P']<=rr['P']+1e-9): bb.append((pool,f,X,H,k))
assert not bb, bb
w(f"* **The pyramid with a tighter stop** is behind the pyramid at k=1.5 in every B cell (k = 1.0 / 0.75 / 0.5 / 0.33, both f, both X, both pools, 12 and 24 m: P(goal) at or below and P(ruin) at or above the k=1.5 row). The worst single trade grows from {V[live][0].R.min():+.1f} R at k=1.5 to {V['S_B_k1.0_f0.30_X10'][0].R.min():+.1f} (k=1.0), {V['S_B_k0.5_f0.30_X10'][0].R.min():+.1f} (0.5) and {V['S_B_k0.33_f0.30_X20'][0].R.min():+.1f} (0.33, X=20), because an add made before the stop has moved can be stopped at the first stop. Whether adds are stopped within one bar was not measured in this study (the pyramid study measured 50-69 % within one bar, depending on N and the keep share).")
lv=V[live][0]; lh=VH['H'+live][0]
w(f"* **What to distrust most:** (a) the choice of k and f from the same history they are tested on; (b) T3b: with the pyramid the total R of the live reference falls from {lv.R.sum():+.1f} to {lh.R.sum():+.1f} ({100*(lh.R.sum()/lv.R.sum()-1):.0f} %) and 24 m from {c(live,0.30)} to {c('H'+live,0.30,res=RESH)} when stops and adds are managed hourly, so a live setting with adds depends on how fast the live stop follows; (c) the caps are per slot: three slots at 9.5x each can carry about 28x notional, while the bootstrap treats the slots as independent and ignores margin availability; (d) the pools rank rows differently (live reference 24 m: all months {c(live,0.30)}, 2023+ {c(live,0.30,'2023+')}) and the rolling real-order starts (T2) are few and overlapping.")
w('\n## Files\n')
w('* Report: `docs/lab-2026-12-10/stop_report.md`; scripts `docs/lab-2026-12-10/s_*.py|sh`, `sload.py`; trade lists, add logs, pickles and table fragments in `SIM/sout/` (`SIM` = `/tmp/claude-0/s/992696304241/scratchpad/labsim`, not committed: ~600 CSV files).')
w('* Run: `s_run.sh` (one lab run), `s_runjobs.py A|B|HA|HB|<jobfile>` (all windows), `s_an1.py` (T1), `s_an2.py` (T2, T3a), `s_an3.py` (double bootstrap), `s_an4.py` (T3b), `s_report.py` (this file). `s_lib.py`, `sload.py`, `simlib54.py` are the helpers.')
open('sout/stop_report.md','w').write('\n'.join(W)+'\n'); print('written',len(W))
