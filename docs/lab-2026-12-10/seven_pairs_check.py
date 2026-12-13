import pandas as pd, numpy as np
t=pd.read_pickle('SCRATCH/labsim/f_trades.pkl')
ORDER=['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT','LINKUSDT','AVAXUSDT','LTCUSDT']
RK={s:i for i,s in enumerate(ORDER)}
def path(tr,f,maxopen,E0=54.0,goal=1000.0,ruin=12.0,horizon=None,stop_goal=True):
    E=E0; op=[]; taken=0
    for (en,ex,R) in tr:
        if horizon is not None and en>=horizon: break
        op.sort()
        while op and op[0][0]<=en:
            E=max(E+op.pop(0)[1],0.0)
            if E<ruin: return E,2,taken
            if stop_goal and E>=goal: return E,1,taken
        if len(op)>=maxopen: continue
        op.append((ex,f*E*R)); taken+=1
    op.sort()
    for ex,p in op:
        if horizon is not None and ex>horizon: continue
        E=max(E+p,0.0)
        if E<ruin: return E,2,taken
        if stop_goal and E>=goal: return E,1,taken
    return E,0,taken
def boot(d,f,mo,months,H=24,NP=2000,seed=11):
    rng=np.random.default_rng(seed)
    d=d.assign(mm=d.entry_t.dt.to_period('M')); blocks={}
    for m,g in d.groupby('mm'):
        ms=m.start_time.value//10**6
        blocks[m]=[(r.entry_time_ms-ms,r.exit_time_ms-r.entry_time_ms,r.R,RK[r.symbol]) for r in g.itertuples()]
    SLOT=31*86400000; S=[];E=[]
    for p in range(NP):
        tr=[]
        for h in range(H):
            m=months[rng.integers(len(months))]
            for (off,dur,R,rk) in blocks.get(m,[]): tr.append((h*SLOT+off,h*SLOT+off+dur,R,rk))
        tr.sort(key=lambda x:(x[0],x[3]))
        e,s,_=path([(a,b,c) for a,b,c,_ in tr],f,mo,horizon=H*SLOT); S.append(s);E.append(e)
    S=np.array(S); return f"{(S==1).mean()*100:.0f}/{(S==2).mean()*100:.0f} med {np.median(E):.0f}"
allm=list(pd.period_range('2021-01','2026-11',freq='M')); late=list(pd.period_range('2023-01','2026-11',freq='M'))
d0=t['4h_96_on'].copy()
sets={'4p':ORDER[:4],'6p (4+SOL,DOGE)':ORDER[:6],'7p (4+SOL,DOGE,ADA)':ORDER[:7],'10p':ORDER}
for name,S in sets.items():
    d=d0[d0.symbol.isin(S)].sort_values('entry_time_ms')
    tr=sorted([(r.entry_time_ms,r.exit_time_ms,r.R,RK[r.symbol]) for r in d.itertuples()],key=lambda x:(x[0],x[3]))
    tk={mo:path([(a,b,c) for a,b,c,_ in tr],0.0,mo,stop_goal=False)[2]/72 for mo in (2,3,4)}
    w=d.R[d.R>0].sum(); l=-d.R[d.R<=0].sum()
    print(f"\n{name}: signals {len(d)/72:.1f}/mo, taken mo2 {tk[2]:.1f} mo3 {tk[3]:.1f} mo4 {tk[4]:.1f}; avg R {d.R.mean():+.3f} PF {w/l:.2f} total/yr {d.R.sum()/6:+.1f}")
    for f in (0.15,0.20):
        print(f"   f={f:.2f}: all mo2 {boot(d,f,2,allm)} | mo3 {boot(d,f,3,allm)} || 2023+ mo2 {boot(d,f,2,late)} | mo3 {boot(d,f,3,late)} || 12m mo3 {boot(d,f,3,allm,H=12)}")
