"""T3b: stops managed on 1h candles (LAB_STOP_HOURLY=1) against the lab as is. Needs s_an1.py HS_ and s_an2.py HS_ first."""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
V0=pd.read_pickle('sout/t1_V.pkl'); V1=pd.read_pickle('sout/t1_V_hourly.pkl')
R0,_=pd.read_pickle('sout/t2.pkl'); R1,_=pd.read_pickle('sout/t2_hourly.pkl')
cell=lambda r,H:f"{100*r[H]['P']:.0f} / {100*r[H]['R']:.0f}, {r[H]['med']:.0f}"
out=open('sout/T3b.md','w'); P=lambda x='':out.write(x+'\n')
P('## T3b. Stop timing: management on 1h candles against the lab as is (4h bars)\n')
P('`LAB_STOP_HOURLY=1`: the exit test, partial, ratchet (best price, break-even, keep, trail) and the pyramid adds with their stop rule run on each 1h candle inside the signal bar, in order; entries, signal exits, the daily-RSI lock and funding stay on the 4h bar. A stop that a candle moves is tested from the NEXT candle (within a candle a touch of both stop and the favourable extreme still resolves as the stop). The initial stop is set at the entry (the 4h close) and tested from the next candle in both modes, so what this changes is how fast break-even, keep, trail and add-stops follow the price. 5-minute data is not used: the live bot polls every 5 minutes, so this is a bound on the lag, not the live behaviour.\n')
P('Cells: P(goal) / P(ruin) %, median end equity; pool all, capm 9.5, 3 slots, f=0.30 for A rows and the f of the B row.\n')
P('| variant | f | n lab / hourly | avg R lab | avg R hourly | total R lab | total R hourly | win % lab / hourly | 12m lab | 12m hourly | 24m lab | 24m hourly |'); P('|---|---|---|---|---|---|---|---|---|---|---|---|')
for nm,(d,a,n,f,X,k) in V0.items():
    if not (n==0 or X==10): continue
    nh='H'+nm; d1=V1[nh][0]
    key0=(nm,f,C_LIVE,'all',0.0); key1=(nh,f,C_LIVE,'all',0.0)
    P(f"| {nm[2:]} | {f:.2f} | {len(d)} / {len(d1)} | {d.R.mean():+.3f} | {d1.R.mean():+.3f} | {d.R.sum():+.1f} | {d1.R.sum():+.1f} | {100*(d.R>0).mean():.1f} / {100*(d1.R>0).mean():.1f} | {cell(R0[key0],12)} | {cell(R1[key1],12)} | {cell(R0[key0],24)} | {cell(R1[key1],24)} |")
P('\n### Share of stop exits that happen at a stop that has been moved (reason stop, exit above the initial stop) and the hold time\n')
P('| variant | stop exits lab / hourly, % | at initial stop lab / hourly, % | median hold h lab / hourly |'); P('|---|---|---|---|')
for nm,(d,a,n,f,X,k) in V0.items():
    if not (n==0 or X==10): continue
    d1=V1['H'+nm][0]
    P(f"| {nm[2:]} | {100*(d.reason=='stop').mean():.0f} / {100*(d1.reason=='stop').mean():.0f} | {100*at_initial_stop(d).mean():.0f} / {100*at_initial_stop(d1).mean():.0f} | {d.hold_h.median():.0f} / {d1.hold_h.median():.0f} |")
out.close(); print('ok')
