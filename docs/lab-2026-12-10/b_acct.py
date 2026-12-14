"""T3 account tables for the breadth study -> bout/tables_b.md (needs bout/trades.pkl from b_an.py)"""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
import json, numpy as np, pandas as pd
import simlib_b as sl
from simlib_b import boot, blocks
SIM='/tmp/claude-0/s/992696304241/scratchpad/labsim'
base,wide=pd.read_pickle(f'{SIM}/bout/trades.pkl'); sets=json.load(open(f'{SIM}/bout/sets.json')); U7=sets['U7']; UALL=sorted(set(U7+sets['UNEW']))
SLOT=31*86400000.0; NP=2000
mths=pd.period_range('2021-01','2026-11',freq='M'); draws=np.random.default_rng(12345).integers(0,len(mths),size=(NP,24)).astype(np.int64)
U7RK={s:i for i,s in enumerate(['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT'])}
def get(level,syms,u7rk=False):
    d=base if level=='n' else pd.concat([base[base.symbol.isin(U7)],wide[~wide.symbol.isin(U7)]],ignore_index=True)
    d=d[d.symbol.isin(syms)].copy()
    if u7rk: d['rk']=d.symbol.map(U7RK)
    d=d.assign(en=d.entry_time_ms.astype('int64'),ex=d.exit_time_ms.astype('int64'),mq=0.0)
    return d.sort_values(['en','rk']).reset_index(drop=True)
def taken_month(d,k):
    op=[]; n=0; cnt={}
    for en,ex,m in zip(d.en.values,d.ex.values,d.m.values):
        op=[x for x in op if x>en]
        if len(op)<k: op.append(ex); cnt[m]=cnt.get(m,0)+1
    c=[cnt.get(m,0) for m in mths]; return np.median(c),np.mean(c)
def acct(d,f,slots):
    bl=blocks(d,mths); capm=0.95*30/slots; o={}
    for H in (12,24):
        E,S,_=boot(*bl,draws,H,SLOT,f,slots,True,capm); Ef,_,_=boot(*bl,draws,H,SLOT,f,slots,False,capm)
        o[H]=((S==1).mean(),(S==2).mean(),float(np.median(Ef)))
    return o
def margin(d,f,slots,n=100000):
    sp=d.stop_pct.values; r=np.random.default_rng(5); cap=0.95*30/slots
    x=r.choice(sp,size=(n,slots)); capped=np.minimum(f/x,cap).sum(1); unc=(f/x).sum(1)
    return np.median(capped),np.percentile(capped,95),np.median(unc),np.percentile(unc,95)
out=[]; P=out.append
P('## T3. Account (start 54, goal 1000, ruin below 12, month-block bootstrap, 2000 paths, pool 2021-01..2026-11)\n')
P('Per-slot margin cap = 0.95 x 30 / slots (the live rule: each position gets at most 1/slots of the margin), so the sum of notionals cannot pass 28.5x by construction. "Median / p95 total notional" = all slots full, trades drawn at random from the set\'s trade list, notional of each = min(f / stop distance, cap); the "uncapped" figures use f / stop distance without the cap and are flagged when above 28.5x (about the 30x the venue allows at this leverage). Ties between simultaneous signals are broken by a fixed random order of the coins (U7 reference rows: the earlier fixed order). Cell = P(goal) % / P(ruin) %, median end equity.\n')
P('| set | cost | slots | f | 12 m | 24 m | trades taken per month (median / mean) | total notional x acct: median / p95 (capped) | uncapped median / p95 | exceeds 28.5x uncapped |'); P('|'+'---|'*10)
res={}
def line(label,lvl,syms,slots,f,u7rk=False):
    d=get(lvl,syms,u7rk); a=acct(d,f,slots); tm=taken_month(d,slots); mg=margin(d,f,slots); res[(label,lvl,slots,f)]=(a,tm,mg)
    flag='YES' if mg[3]>28.5 else ('median' if mg[2]>28.5 else 'no')
    P(f"| {label} | {'5+5' if lvl=='n' else '5+15 non-U7'} | {slots} | {f:.2f} | {100*a[12][0]:.0f} / {100*a[12][1]:.0f}, {a[12][2]:.0f} | {100*a[24][0]:.0f} / {100*a[24][1]:.0f}, {a[24][2]:.0f} | {tm[0]:.0f} / {tm[1]:.1f} | {mg[0]:.1f} / {mg[1]:.1f} | {mg[2]:.1f} / {mg[3]:.1f} | {flag} |")
for f in (0.30,0.20): line('U7 (reference)','n',U7,3,f,True)
combos=[(3,0.30),(3,0.20),(5,0.20),(5,0.12),(8,0.12),(8,0.08),(12,0.08),(12,0.05)]
for lvl in ('n','w'):
    for s,f in combos: line('UALL',lvl,UALL,s,f)
# min order
P('\n### Minimum order size (account 54 USDT; notional = min(f / stop distance, cap) x 54)\n')
P('| slots | f | median stop % (UALL) | notional at the median stop, USDT | share of UALL trades under 5 USDT | under 20 USDT | median notional over trades |'); P('|---|---|---|---|---|---|---|')
d=get('n',UALL); sp=d.stop_pct.values
for s,f in combos:
    cap=0.95*30/s; nn=np.minimum(f/sp,cap)*54; med=np.median(sp)
    P(f"| {s} | {f:.2f} | {100*med:.1f} | {min(f/med,cap)*54:.1f} | {100*(nn<5).mean():.1f} % | {100*(nn<20).mean():.1f} % | {np.median(nn):.1f} |")
open(f'{SIM}/bout/tables_b.md','w').write('\n'.join(out)+'\n'); pd.to_pickle(res,f'{SIM}/bout/acct.pkl'); print('part B ok')
