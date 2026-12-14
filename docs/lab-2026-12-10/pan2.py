import sys; sys.path.insert(0,'.')
import numpy as np, pandas as pd
from pload import *
from simlib54 import *
V,A=pd.read_pickle('p_data.pkl')
vs=[('BASE',0,0,'S0')]+[(f'P{n}_{st}_{r}',n,st,r) for n in (2,3,4) for st in (0.5,1.0,1.5) for r in ('S0','S1','S2')]
adj={}  # (name,f,mo) -> dataframe
for name,n,st,r in vs[1:]:
    if r=='S1': continue
    base=f'P{n}_{st}_S0' if (r=='S2' and st>0.5) else name
    for f,mo in ((0.30,3),(0.30,2),(0.20,3),(0.20,2)):
        key=f'LQ{int(f*100)}_{mo}_{base}'
        adj[(name,f,mo)]=load_p(key,n,False)[0]
pd.to_pickle(adj,'p_adj.pkl')
def arr(d):
    d=d.assign(en=d.entry_time_ms.astype('int64'),ex=d.exit_time_ms.astype('int64'),mq=0.0).sort_values(['en','rk']).reset_index(drop=True); return d
SLOT=31*86400000.0; NP=2000; rows=[]
for pn,(m0,m1) in {'all':('2021-01','2026-11'),'2023+':('2023-01','2026-11')}.items():
    mths=pd.period_range(m0,m1,freq='M'); rg=np.random.default_rng(12345); draws=rg.integers(0,len(mths),size=(NP,24)).astype(np.int64)
    for name,n,st,r in vs:
        for f in (0.30,0.20):
            for mo in (3,2):
                for a in ((0,1) if (name,f,mo) in adj else (0,)):
                    d=arr(adj[(name,f,mo)] if a else V[name]); bl=blocks(d,mths); rec=dict(pool=pn,var=name,adj=a,f=f,mo=mo,worst=d.R.min(),n=len(d))
                    for H in (12,24):
                        E,Sx,_=boot(*bl,draws,H,SLOT,f,mo,True,0.0); m=summ(E,Sx); Ef,Sf,_=boot(*bl,draws,H,SLOT,f,mo,False,0.0)
                        rec.update({f'P{H}':m['Pgoal'],f'R{H}':m['Pruin'],f'med{H}':np.median(Ef),f'p25_{H}':np.percentile(Ef,25),f'p75_{H}':np.percentile(Ef,75)})
                    rows.append(rec)
    print(pn,flush=True)
rb=pd.DataFrame(rows); rb.to_pickle('p_boot.pkl'); rb.to_csv('p_boot.csv',index=False)
# rolling starts
starts=pd.date_range('2021-01-01','2025-12-01',freq='MS'); DE=pd.Timestamp('2026-12-01'); rr=[]
for name,n,st,r in vs:
    for f in (0.30,0.20):
        for mo in (3,2):
            for a in ((0,1) if (name,f,mo) in adj else (0,)):
                d=arr(adj[(name,f,mo)] if a else V[name]); en=d.en.values.astype(float); ex=d.ex.values.astype(float); R=d.R.values; z=np.zeros(len(d))
                rec=dict(var=name,adj=a,f=f,mo=mo)
                for H in (12,24):
                    res=[]
                    for s in starts:
                        e=s+pd.DateOffset(months=H)
                        if e>DE: continue
                        i0=np.searchsorted(en,s.value//10**6); i1=np.searchsorted(en,e.value//10**6)
                        E,St,_=simpath(en[i0:i1],ex[i0:i1],R[i0:i1],z[i0:i1],z[i0:i1],f,mo,float(e.value//10**6),True,0.0); res.append(St)
                    res=np.array(res); rec[f'rP{H}']=(res==1).mean(); rec[f'rR{H}']=(res==2).mean()
                rr.append(rec)
pd.DataFrame(rr).to_pickle('p_roll.pkl'); pd.DataFrame(rr).to_csv('p_roll.csv',index=False); print('done')
