"""T1: per-variant trade statistics (A and B), plus the cap check. Writes sout/T1.md and sout/t1.pkl."""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
pre=sys.argv[1] if len(sys.argv)>1 else 'S_'      # 'S_' lab as is, 'HS_' hourly management
out=open(f'sout/T1{"" if pre=="S_" else "_hourly"}.md','w'); P=lambda x='':out.write(x+'\n')
BASE0=load_s(pre+'BASE0',0)[0]
V={}   # name -> (d, adds, n, f, X, k)
for k in KS_A: V[pre+f'A_k{k}']=(*load_s(pre+f'A_k{k}',0,0.01,True),0,0.30,None,k)
for k in KS_B:
    for f in FS:
        for X in XS:
            nm=pre+f'B_k{k}_f{f}_X{X}'; d,a=load_s(nm,3,0.01,True); V[nm]=(d,a,3,float(f),int(X),k)
pd.to_pickle(V,f'sout/t1_V{"" if pre=="S_" else "_hourly"}.pkl')
Sx={nm:st_(v[0]) for nm,v in V.items()}; SB=st_(BASE0)
def mult(d,a,n,f,k):
    sp=d.stop_pct.values; m1=np.minimum(f/sp,C_LIVE)
    after=m1.copy()
    if n and a is not None and len(a):
        fp=np.minimum(0.01/d.stop_pct,1.9)/n
        key=pd.Series(range(len(d)),index=pd.MultiIndex.from_frame(d[['symbol','entry_time_ms','first_entry']]))
        j=a.assign(i=[key.get((s,t,fe),-1) for s,t,fe in zip(a.symbol,a.entry_time_ms,a.first_entry)])
        j=j[j.i>=0]; mx=j.groupby('i').notional_after.max()
        parts=np.ones(len(d)); parts[mx.index.values]=(mx.values/fp.values[mx.index.values])
        after=m1*parts
    return m1,after
pcs=lambda x:f'{x:.1f}'
P('## T1a. Trade statistics per variant (7 pairs, 4h / 96 bars / 1h gate on, live exit rules at LEVERAGE 2, 2020-12..2026-12 windows as in the pyramid study)\n')
P('R = result in units of the FIRST fill\'s risk at the initial stop (= the entry risk f; ret / (0.01 / N), N = 1 without pyramid, 3 with). A variants: no pyramid. B variants: N=3, step 0.5 ATR, stop rule S1, keep 0.5, liquidation check `f:3`, `LAB_PYRAMID_MAXX=f:X:9.5`. "at initial stop" = share of trades whose exit is a stop fill at or beyond the initial stop price (stops that were moved up first are not counted).\n')
P('| variant | n | >=1 add | all adds | win % | avg R | median R | PF | total R | R/yr | worst | p1 | p5 | max loss streak | at initial stop | median hold h |'); P('|'+'---|'*16)
rowsA=[]
def t1a(nm,d,a,n,f,X):
    s=Sx[nm]; ini=at_initial_stop(d).mean()*100
    a1=(d.adds>=1).mean()*100 if n else 0; a2=(d.adds>=n-1).mean()*100 if n else 0
    return f"| {nm[len(pre):]} | {s['n']} | {a1:.0f} % | {a2:.0f} % | {s['win']:.1f} | {s['avg']:+.3f} | {s['med']:+.2f} | {s['pf']:.2f} | {s['tot']:+.1f} | {s['ty']:+.1f} | {s['worst']:+.1f} | {s['q'][0]:+.2f} | {s['q'][1]:+.2f} | {s['maxL']} | {ini:.0f} % | {d.hold_h.median():.0f} |"
s=SB; P(f"| BASE (k=1.5, no pyramid) | {s['n']} | 0 % | 0 % | {s['win']:.1f} | {s['avg']:+.3f} | {s['med']:+.2f} | {s['pf']:.2f} | {s['tot']:+.1f} | {s['ty']:+.1f} | {s['worst']:+.1f} | {s['q'][0]:+.2f} | {s['q'][1]:+.2f} | {s['maxL']} | {at_initial_stop(BASE0).mean()*100:.0f} % | {BASE0.hold_h.median():.0f} |")
for nm,(d,a,n,f,X,k) in V.items(): P(t1a(nm,d,a,n,f,X))
P('\n## T1b. Stop distance, first-position size, periods, sides, and total R minus BASE\n')
P('Multiples are account multiples at the variant\'s entry risk f (A rows: f=0.30): first position = min(f / stop_pct, C) with C = 9.5 (0.95 x 30 / 3). "After adds" = the largest cost-basis notional the trade reached (m1 x parts held at the last add, adds that the X cut shortened counted by their size); it is measured at cost, while X limits the mark-to-market value including the gain, so values above X occur. total R minus BASE: month-block bootstrap 95 % interval (4000 resamples, * = interval excludes 0). R is in units of each variant\'s own risk at the stop and the position sizes differ, so these differences are in risk units, not in account terms (see T2).\n')
P('| variant | f | median stop % | first position, median / p10 / p90 | after adds, median / p10 / p90 | avg R 2020-22 | 2023-24 | 2025-26 | avg R long | avg R short | n long / short | total R minus BASE [95 %] |'); P('|'+'---|'*12)
def t1b(label,d,a,n,f):
    m1,after=mult(d,a,n,f,None)
    pr=[d[(d.entry_t>=x)&(d.entry_t<y)].R.mean() for x,y in per]
    lg=d[d.side=='long']; sh=d[d.side=='short']
    dd,lo,hi=diff_ci(d,BASE0) if label!='BASE' else (0,0,0)
    ci='-' if label=='BASE' else f"{dd:+.1f} [{lo:+.1f}, {hi:+.1f}]{'*' if lo>0 or hi<0 else ''}"
    q=lambda x:f'{np.median(x):.1f} / {np.percentile(x,10):.1f} / {np.percentile(x,90):.1f}'
    return f"| {label} | {f:.2f} | {100*d.stop_pct.median():.1f} | {q(m1)} | {q(after)} | {pr[0]:+.3f} | {pr[1]:+.3f} | {pr[2]:+.3f} | {lg.R.mean():+.3f} | {sh.R.mean():+.3f} | {len(lg)} / {len(sh)} | {ci} |"
P(t1b('BASE',BASE0,None,0,0.30))
for nm,(d,a,n,f,X,k) in V.items(): P(t1b(nm[len(pre):],d,a,n,f))
P('\n## Cap check (RISK 1 %, LEVERAGE 2: the lab caps the risk-sized notional at 0.95 x 2 = 1.9 x equity)\n')
P('| variant | trades with 0.01 / stop_pct > 1.9 | largest 0.01 / stop_pct | smallest stop % |'); P('|---|---|---|---|')
for nm,(d,a,n,f,X,k) in V.items():
    c=0.01/d.stop_pct; P(f"| {nm[len(pre):]} | {(c>1.9).sum()} | {c.max():.3f} | {100*d.stop_pct.min():.3f} |")
out.close(); print('ok')
