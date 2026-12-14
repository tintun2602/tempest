"""Cadence study tables: per-row statistics (C1), account level (C2), slippage stress (C3). Writes cout/C1.md C2.md C3.md and cout/c_res.pkl."""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
MODE_TXT={'M0':'4h bars (lab as is)','M1':'1h path, ratchet path, add stop now','M2':'1h path, ratchet bar, add stop now','M3':'1h path, ratchet bar, add stop bar',
          'M4':'5m path, ratchet path, add stop now (live today)','M5':'5m path, ratchet bar, add stop now','M6':'5m path, ratchet bar, add stop bar'}
ROWS=[]   # (label, file name, n, f, mode)
for m in ('M0','M1','M2','M4','M5'): ROWS.append((f'A {m}',f'C_A_{m}',0,None,m))
for f,fn in ((0.30,'B30'),(0.20,'B20')):
    for m in MODE_TXT: ROWS.append((f'B f={f:.2f} {m}',f'C_{fn}_{m}',3,f,m))
D={}
for lab,fn,n,f,m in ROWS:
    d,a=load_s(fn,n,0.01,True,'cout'); D[lab]=(d,a,n,f,m)
pd.to_pickle(D,'cout/c_D.pkl')
def stopwin(d,a,n):
    if n==0 or a is None or not len(a): return '-'
    j=a.merge(d[['symbol','entry_time_ms','first_entry','exit_time_ms','reason']],on=['symbol','entry_time_ms','first_entry'],how='left')
    dt=(j.exit_time_ms-j.add_time_ms)/3.6e6; st=(j.reason=='stop')
    return ' / '.join(f"{100*((dt<=h+1e-6)&st).mean():.0f}" for h in (1,4,24))
out=open('cout/C1.md','w'); P=lambda x='':out.write(x+'\n')
P('## C1. Trade statistics per row (7 pairs, k=1.5, the five windows; R in units of the first fill\'s risk, RISK 1 %)\n')
P('"Add stopped <= 1 / 4 / 24 h" = share of ALL adds whose trade ends by a stop (not a signal exit) within that many hours after the add candle closes. In M0 and M1 the exit time is a 4h-bar or 1h-candle close, so the 1 h and 4 h cells are coarse there.\n')
P('| row | mode | trades | win % | avg R | PF | total R | worst | p1 | trades with add | add stopped <=1 / 4 / 24 h, % | median hold h |'); P('|---|---|---|---|---|---|---|---|---|---|---|---|')
for lab,(d,a,n,f,m) in D.items():
    s=st_(d); P(f"| {lab} | {m} | {s['n']} | {s['win']:.1f} | {s['avg']:+.3f} | {s['pf']:.2f} | {s['tot']:+.1f} | {s['worst']:+.1f} | {s['q'][0]:+.2f} | {100*(d.adds>=1).mean() if n else 0:.0f} % | {stopwin(d,a,n)} | {d.hold_h.median():.0f} |")
P('\nModes: '+'; '.join(f'**{k}** {v}' for k,v in MODE_TXT.items()))
out.close()
cell=lambda r,H:f"{100*r[H]['P']:.0f} / {100*r[H]['R']:.0f}, {r[H]['med']:.0f}"
RES={}
def run(lab,d,f,pool,slip,n):
    k=(lab,f,pool,slip)
    if k not in RES: RES[k]=sizing(slip_adj(d,slip,n) if slip>0 else d,f,C_LIVE,pool)
    return RES[k]
out=open('cout/C2.md','w'); P=lambda x='':out.write(x+'\n')
P('## C2. Account level (start 54, goal 1000, ruin below 12, 3 slots, capm 9.5, month-block bootstrap, 2000 paths, same draws for every row)\n')
P('Cell = P(goal) % / P(ruin) %, median end equity. A rows are shown at f=0.20 and f=0.30; B rows at the f they were run with (the lab flags depend on f).\n')
for pool in ('all','2023+'):
    P(f'\n### Pool {pool}\n'); P('| row | f | 12 m | 24 m |'); P('|---|---|---|---|')
    for lab,(d,a,n,f,m) in D.items():
        for ff in ((0.20,0.30) if n==0 else (f,)):
            r=run(lab,d,ff,pool,0.0,n); P(f"| {lab} | {ff:.2f} | {cell(r,12)} | {cell(r,24)} |")
out.close()
out=open('cout/C3.md','w'); P=lambda x='':out.write(x+'\n')
P('## C3. Extra slippage of 0.10 % of price on every stop exit (pool all, main cells)\n')
P('| row | f | avg R | total R | 12 m | 24 m | 24 m without slippage |'); P('|---|---|---|---|---|---|---|')
for lab,(d,a,n,f,m) in D.items():
    dd=slip_adj(d,0.001,n)
    for ff in ((0.20,0.30) if n==0 else (f,)):
        r=run(lab,d,ff,'all',0.001,n); r0=run(lab,d,ff,'all',0.0,n)
        P(f"| {lab} | {ff:.2f} | {dd.R.mean():+.3f} | {dd.R.sum():+.1f} | {cell(r,12)} | {cell(r,24)} | {cell(r0,24)} |")
out.close()
pd.to_pickle(RES,'cout/c_res.pkl'); print('ok')
