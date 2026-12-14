"""T2 (account level) and T3a (stop slippage). usage: s_an2.py <prefix>   prefix 'S_' lab as is, 'HS_' hourly management.
Writes sout/T2<sfx>.md, sout/T3a<sfx>.md and sout/t2<sfx>.pkl."""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
pre=sys.argv[1] if len(sys.argv)>1 else 'S_'
sfx='' if pre=='S_' else '_hourly'
V=pd.read_pickle(f'sout/t1_V{sfx}.pkl')          # name -> (d, adds, n, f, X, k)
BASE0=load_s(pre+'BASE0',0)[0]
RES={}   # (name, f, capm, pool, slip) -> {12:..,24:..}
def run(name,d,f,capm,pool,slip=0.0,n=0):
    key=(name,f,capm,pool,slip)
    if key not in RES:
        dd=slip_adj(d,slip,n) if slip>0 else d
        RES[key]=sizing(dd,f,capm,pool)
    return RES[key]
cell=lambda r,H:f"{100*r[H]['P']:.0f} / {100*r[H]['R']:.0f}, {r[H]['med']:.0f}"
out=open(f'sout/T2{sfx}.md','w'); P=lambda x='':out.write(x+'\n')
A=[(nm,v) for nm,v in V.items() if v[2]==0]; B=[(nm,v) for nm,v in V.items() if v[2]==3]
P('## T2. Account level: start 54, goal 1000, ruin below 12, 3 slots, month-block bootstrap, 2000 paths (same draws for every row), 12 and 24 months\n')
P('Cell = P(goal) % / P(ruin) %, median end equity (median of the paths without stopping at the goal). `capm` = cap on the first position as a multiple of the account: 9.5 = 0.95 x 30 / 3 (live), 15.8 = 0.95 x 50 / 3. The cap scales the whole trade, adds included, as in the pyramid study; the extra live limit on the total (X) is in the lab runs of the B rows. Pool "all" = months 2021-01..2026-11, "2023+" = 2023-01..2026-11. A rows: no pyramid, risk f at the initial stop. B rows: N=3 pyramid with the caps, run at the f shown.\n')
for pool in ('all','2023+'):
    for capm in (C_LIVE,C_50X):
        P(f'\n### A variants (no pyramid), pool {pool}, capm {capm}\n')
        P('| k | f=0.20, 12m | f=0.20, 24m | f=0.30, 12m | f=0.30, 24m | f=0.40, 12m | f=0.40, 24m |'); P('|---|---|---|---|---|---|---|')
        for nm,(d,a,n,f,X,k) in A:
            cs=[]
            for ff in (0.20,0.30,0.40):
                r=run(nm,d,ff,capm,pool); cs+= [cell(r,12),cell(r,24)]
            P(f"| {k} | "+' | '.join(cs)+' |')
    P(f'\n### B variants (N=3 pyramid, S1, caps), pool {pool}, capm {C_LIVE}\n')
    P('| k | f | X | 12m | 24m |'); P('|---|---|---|---|---|')
    for nm,(d,a,n,f,X,k) in B:
        r=run(nm,d,f,C_LIVE,pool); P(f"| {k} | {f:.2f} | {X} | {cell(r,12)} | {cell(r,24)} |")
# reference rows
P('\n### Reference rows and check against the pyramid study (pool all, f=0.30, 3 slots)\n')
P('| row | capm | 12m | 24m | note |'); P('|---|---|---|---|---|')
live=pre+'B_k1.5_f0.30_X10'; dl=V[live][0]
rep=load_s('KS_A30_P3_0.5',3,0.01,False,'pout')[0]     # pyramid study, k=1.5 N=3 S1 keep .5, LIQ 0.30:3, no caps
bas=BASE0
for lbl,d,capm,note in [('live reference: k=1.5, N=3, X=10, f=0.30 (this study, caps)',dl,C_LIVE,'lab flag MAXX 0.30:10:9.5 + LIQ 0.30:3'),
                        ('same trades, no cap in the account sim',dl,0.0,''),
                        ('pyramid study P3_0.5_S1 as run (no caps, LIQ 0.30:3) loaded from pout/KS_A30_P3_0.5',rep,0.0,'earlier study, same method'),
                        ('BASE (k=1.5, no pyramid), capm 9.5',bas,C_LIVE,''),
                        ('BASE, no cap',bas,0.0,'pyramid study: 27 / 47 at 12m, 37 / 57 at 24m')]:
    key=(lbl,0.30,capm,'all',0.0)
    if key not in RES: RES[key]=sizing(d,0.30,capm,'all')
    r=RES[key]; P(f"| {lbl} | {capm} | {cell(r,12)} | {cell(r,24)} | {note} |")
# rolling
P('\n### Rolling real-order starts (monthly starts 2021-01..2025-12 that end by 2026-12; 60 starts at 12 months, 48 at 24 months; P(goal) / P(ruin), %)\n')
P('| variant | f | capm | 12m | 24m |'); P('|---|---|---|---|---|')
RO={}
for nm,(d,a,n,f,X,k) in V.items():
    if n==0 and True: fs=[(0.30,C_LIVE),(0.20,C_LIVE)]
    elif X==10: fs=[(f,C_LIVE)]
    else: continue
    for ff,cp in fs:
        r=rolling(d,ff,cp); RO[(nm,ff,cp)]=r
        P(f"| {nm[len(pre):]} | {ff:.2f} | {cp} | {100*r[12][0]:.0f} / {100*r[12][1]:.0f} (n={r[12][2]}) | {100*r[24][0]:.0f} / {100*r[24][1]:.0f} (n={r[24][2]}) |")
out.close()
pd.to_pickle((RES,RO),f'sout/t2{sfx}.pkl')
# T3a slippage
out=open(f'sout/T3a{sfx}.md','w'); P=lambda x='':out.write(x+'\n')
P('## T3a. Extra slippage on stop exits (applied to every exit with reason "stop", to the notional still held at the exit, as a share of the exit price)\n')
P('ΔR per trade = slip x held notional x (exit / entry) / (0.01 / N). Cells as in T2 (pool all, capm 9.5, f=0.30 for A and for B f=0.30 rows, f=0.20 for B f=0.20 rows).\n')
P('| variant | f | slip | avg R | total R | PF | 12m | 24m |'); P('|---|---|---|---|---|---|---|---|')
sel=[(nm,v) for nm,v in V.items() if v[2]==0 or v[4]==10]
for nm,(d,a,n,f,X,k) in sel:
    for slip in (0.0,0.001,0.0025):
        dd=slip_adj(d,slip,n) if slip>0 else d; R=dd.R; r=run(nm,d,f,C_LIVE,'all',slip,n)
        P(f"| {nm[len(pre):]} | {f:.2f} | {100*slip:.2f} % | {R.mean():+.3f} | {R.sum():+.1f} | {R[R>0].sum()/-R[R<0].sum():.2f} | {cell(r,12)} | {cell(r,24)} |")
# A variants also at f=0.20
P('\n### A variants at f=0.20 and f=0.40 under slippage (pool all, capm 9.5)\n')
P('| variant | f | slip | 12m | 24m |'); P('|---|---|---|---|---|')
for nm,(d,a,n,f,X,k) in A:
    for ff in (0.20,0.40):
        for slip in (0.0,0.001,0.0025):
            r=run(nm,d,ff,C_LIVE,'all',slip,0); P(f"| {nm[len(pre):]} | {ff:.2f} | {100*slip:.2f} % | {cell(r,12)} | {cell(r,24)} |")
out.close()
pd.to_pickle((RES,RO),f'sout/t2{sfx}.pkl')
print('ok')
