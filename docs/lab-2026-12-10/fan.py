import sys; sys.path.insert(0,'.')
import numpy as np, pandas as pd
from fload import *
from simlib54 import *
names=[c[0] for c in cfgs]; meta={c[0]:(c[1],int(c[2]),c[3]) for c in cfgs}
T={n:load_cfg(n,meta[n][0],meta[n][1]) for n in names}
pd.to_pickle(T,'f_trades.pkl')
UN=[('4p',S4),('10p',S10)]
def sub(n,u): d=T[n]; return d[d.symbol.isin(S4)] if u=='4p' else d
MONTHS=72.0; YEARS=6.0
per=[('2020-12..2022-12','2020-12-01','2023-01-01'),('2023-01..2024-12','2023-01-01','2025-01-01'),('2025-01..2026-12','2025-01-01','2027-01-01')]
def st(d):
    R=d.sort_values('exit_time_ms').R.values
    w=R[R>0].sum(); l=-R[R<0].sum(); run=m=0
    for r in R:
        run=run+1 if r<0 else 0; m=max(m,run)
    return dict(n=len(R),tpm=len(R)/MONTHS,win=100*(R>0).mean(),avg=R.mean(),med=np.median(R),pf=w/l if l>0 else np.nan,tot=R.sum(),ty=R.sum()/YEARS,maxL=m,hold=d.hold_h.mean()/24,cost=d.cost_R.mean(),
                lg=d[d.side=='long'].R.mean(),sh=d[d.side=='short'].R.mean())
S={}
for n in names:
    for u,_ in UN:
        d=sub(n,u); s=st(d)
        for k,(pn,a,b) in enumerate(per):
            x=d[(d.entry_t>=a)&(d.entry_t<b)]; s[f'avg{k}']=x.R.mean(); s[f'tot{k}']=x.R.sum(); s[f'n{k}']=len(x)
        for y in range(2020,2027): s[f'y{y}']=d[d.entry_t.dt.year==y].R.sum()
        S[(n,u)]=s
# taken signals per month under max_open (real order, no equity)
def taken(d,mo):
    d=d.sort_values(['entry_time_ms','rk']); openx=[]; k=0
    for en,ex in zip(d.entry_time_ms.values,d.exit_time_ms.values):
        openx=[x for x in openx if x>en]
        if len(openx)>=mo: continue
        openx.append(ex); k+=1
    return k
for n in names:
    for u,_ in UN:
        for mo in (2,3,4): S[(n,u)][f'tk{mo}']=taken(sub(n,u),mo)/MONTHS
# T2 bootstrap total R diff vs baseline
BASE='4h_96_on'
months=pd.period_range('2020-12','2026-12',freq='M'); rng=np.random.default_rng(11); idx=rng.integers(0,len(months),size=(4000,len(months)))
mv={(n,u):sub(n,u).groupby('m').R.sum().reindex(months).fillna(0).values for n in names for u,_ in UN}
def ci(a,b):
    x=(mv[a]-mv[b])[idx].sum(1); return np.percentile(x,[2.5,97.5])
for n in names:
    for u,_ in UN:
        c4=ci((n,u),(BASE,'4p')); cs=ci((n,u),(BASE,u))
        S[(n,u)]['ci4']=c4; S[(n,u)]['cis']=cs; S[(n,u)]['d4']=S[(n,u)]['tot']-S[(BASE,'4p')]['tot']; S[(n,u)]['ds']=S[(n,u)]['tot']-S[(BASE,u)]['tot']
pd.to_pickle(S,'f_stats.pkl')
# T3 sizing
SLOT=31*86400000.0; NP=2000; FS=[0.10,0.15,0.20]; MOS=[2,3,4]
rows=[]
for pn,(m0,m1) in {'all':('2021-01','2026-11'),'2023+':('2023-01','2026-11')}.items():
    mths=pd.period_range(m0,m1,freq='M'); rg=np.random.default_rng(12345); draws=rg.integers(0,len(mths),size=(NP,24)).astype(np.int64)
    for n in names:
        for u,_ in UN:
            d=prep(T[n].assign(**{'var':n}),n,4 if u=='4p' else 10,S4); bl=blocks(d,mths)
            for mo in MOS:
                for f in FS:
                    rec=dict(pool=pn,cfg=n,u=u,mo=mo,f=int(f*100))
                    for H in (12,24):
                        E,Sx,_=boot(*bl,draws,H,SLOT,f,mo,True,0.0); m=summ(E,Sx); rec[f'P{H}']=m['Pgoal']; rec[f'R{H}']=m['Pruin']
                        if H==24 and f==0.20:
                            Ef,_,_=boot(*bl,draws,H,SLOT,f,mo,False,0.0); rec['med24']=np.median(Ef); rec['p25']=np.percentile(Ef,25); rec['p75']=np.percentile(Ef,75)
                    rows.append(rec)
    print(pn,'boot done',flush=True)
rb=pd.DataFrame(rows); rb.to_pickle('f_boot.pkl'); rb.to_csv('f_boot.csv',index=False)
starts=pd.date_range('2021-01-01','2025-12-01',freq='MS'); DE=pd.Timestamp('2026-12-01'); rr=[]
for n in names:
    for u,_ in UN:
        d=prep(T[n].assign(**{'var':n}),n,4 if u=='4p' else 10,S4); en=d.en.values.astype(float); ex=d.ex.values.astype(float); R=d.R.values; z=np.zeros(len(d)); sp=d.stop_pct.values
        for mo in MOS:
            for f in FS:
                rec=dict(cfg=n,u=u,mo=mo,f=int(f*100))
                for H in (12,24):
                    res=[]
                    for s in starts:
                        e=s+pd.DateOffset(months=H)
                        if e>DE: continue
                        i0=np.searchsorted(en,s.value//10**6); i1=np.searchsorted(en,e.value//10**6)
                        E,St,_=simpath(en[i0:i1],ex[i0:i1],R[i0:i1],z[i0:i1],sp[i0:i1],f,mo,float(e.value//10**6),True,0.0); res.append(St)
                    res=np.array(res); rec[f'rP{H}']=(res==1).mean(); rec[f'rR{H}']=(res==2).mean(); rec[f'rn{H}']=len(res)
                rr.append(rec)
ra=pd.DataFrame(rr); ra.to_pickle('f_roll.pkl'); ra.to_csv('f_roll.csv',index=False); print('done')
