import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
import numpy as np, pandas as pd
from sload import *
from simlib54 import *
KS_A=['2.0','1.5','1.25','1.0','0.75','0.5','0.33','0.25']
KS_B=['1.5','1.0','0.75','0.5','0.33']
FS=['0.30','0.20']; XS=['10','20']
C_LIVE=9.5; C_50X=15.8
SLOT=31*86400000.0
def nameA(k): return f'S_A_k{k}'
def nameB(k,f,X): return f'S_B_k{k}_f{f}_X{X}'
def arr(d):
    return d.assign(en=d.entry_time_ms.astype('int64'),ex=d.exit_time_ms.astype('int64'),mq=0.0).sort_values(['en','rk']).reset_index(drop=True)
def st_(d):
    R=d.sort_values('exit_time_ms').R.values; w=R[R>0].sum(); l=-R[R<0].sum(); run=m=0
    for r_ in R:
        run=run+1 if r_<0 else 0; m=max(m,run)
    q=np.percentile(R,[1,5])
    return dict(n=len(R),win=100*(R>0).mean(),avg=R.mean(),med=np.median(R),pf=w/l,tot=R.sum(),ty=R.sum()/6,worst=R.min(),q=q,maxL=m)
per=[('2020-12-01','2023-01-01'),('2023-01-01','2025-01-01'),('2025-01-01','2027-01-01')]
months=pd.period_range('2020-12','2026-12',freq='M')
def month_vec(d): return d.groupby('m').R.sum().reindex(months).fillna(0).values
IDX=np.random.default_rng(11).integers(0,len(months),size=(4000,len(months)))
def diff_ci(d,b):
    x=(month_vec(d)-month_vec(b))[IDX].sum(1); lo,hi=np.percentile(x,[2.5,97.5]); return d.R.sum()-b.R.sum(),lo,hi
def at_initial_stop(d):
    s=(d.reason=='stop')
    long_=(d.side=='long')&(d.exit_price<=d.initial_stop*1.0001)
    short_=(d.side=='short')&(d.exit_price>=d.initial_stop*0.9999)
    return s&(long_|short_)
def slip_adj(d,slip,n,risk=0.01):
    """R after an extra `slip` (fraction of price) on every stop exit, on the notional still held at the exit."""
    d=d.copy(); st=(d.reason=='stop')
    d['R']=d.R-np.where(st,slip*d.held*d.exit_price/d.entry_price/(risk/max(n,1)),0.0)
    return d
POOLS={'all':('2021-01','2026-11'),'2023+':('2023-01','2026-11')}
NP=2000
def draws_for(pool):
    m0,m1=POOLS[pool]; mths=pd.period_range(m0,m1,freq='M'); rg=np.random.default_rng(12345)
    return mths, rg.integers(0,len(mths),size=(NP,24)).astype(np.int64)
def sizing(d,f,capm,pool,mo=3):
    mths,draws=draws_for(pool); a=arr(d); bl=blocks(a,mths); out={}
    for H in (12,24):
        E,S,_=boot(*bl,draws,H,SLOT,f,mo,True,capm); Ef,Sf,_=boot(*bl,draws,H,SLOT,f,mo,False,capm)
        out[H]=dict(P=(S==1).mean(),R=(S==2).mean(),med=float(np.median(Ef)))
    return out
def rolling(d,f,capm,mo=3):
    starts=pd.date_range('2021-01-01','2025-12-01',freq='MS'); DE=pd.Timestamp('2026-12-01'); a=arr(d)
    en=a.en.values.astype(float); ex=a.ex.values.astype(float); R=a.R.values; sp=a.stop_pct.values; z=np.zeros(len(a)); out={}
    for H in (12,24):
        res=[]
        for s in starts:
            e=s+pd.DateOffset(months=H)
            if e>DE: continue
            i0=np.searchsorted(en,s.value//10**6); i1=np.searchsorted(en,e.value//10**6)
            E,St,_=simpath(en[i0:i1],ex[i0:i1],R[i0:i1],z[i0:i1],sp[i0:i1],f,mo,float(e.value//10**6),True,capm); res.append(St)
        res=np.array(res); out[H]=((res==1).mean(),(res==2).mean(),len(res))
    return out
