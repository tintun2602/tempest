import sys; sys.path.insert(0,'.')
from load import *; from simlib import *
t=pd.read_pickle('lab_trades_all.pkl')
FS=[0.05,0.10,0.15,0.20,0.25,0.30,0.40]
SLOT=31*86400000.0; NP=2000
rng=np.random.default_rng(12345)
pools={'all 2021-01..2026-11':('2021-01','2026-11'),'2023-01..2026-11':('2023-01','2026-11')}
rows=[]
for pn,(m0,m1) in pools.items():
    months=pd.period_range(m0,m1,freq='M')
    draws=rng.integers(0,len(months),size=(NP,24)).astype(np.int64)
    for V in 'EBA':
        for u in (4,10):
            d=prep(t,V,u,S4); bl=blocks(d,months)
            for mo in (2,3):
                for f in FS:
                    rec=dict(pool=pn,var=V,univ=u,mo=mo,f=int(round(f*100)),trades_per_month=len(bl[3])/len(months))
                    for H in (12,24):
                        E,S,_=boot(*bl,draws,H,SLOT,f,mo,True,0.0); m=summ(E,S)
                        Ef,Sf,_=boot(*bl,draws,H,SLOT,f,mo,False,0.0)
                        rec.update({f'P{H}':m['Pgoal'],f'ruin{H}':m['Pruin'],f'med{H}':np.median(Ef),f'p25_{H}':np.percentile(Ef,25),f'p75_{H}':np.percentile(Ef,75)})
                    rows.append(rec)
rb=pd.DataFrame(rows); rb.to_pickle('t3_boot.pkl'); rb.to_csv('t3_boot.csv',index=False)
# rolling
starts=pd.date_range('2021-01-01','2025-12-01',freq='MS'); DATA_END=pd.Timestamp('2026-12-01')
rows=[]
for V in 'EBA':
    for u in (4,10):
        d=prep(t,V,u,S4); en=d.en.values.astype(np.float64); ex=d.ex.values.astype(np.float64); R=d.R.values; z=np.zeros(len(d)); sp=d.stop_pct.values
        for mo in (2,3):
            for f in FS:
                rec=dict(var=V,univ=u,mo=mo,f=int(round(f*100)))
                for H in (12,24):
                    res=[];fr=[]
                    for s in starts:
                        e=s+pd.DateOffset(months=H)
                        if e>DATA_END: continue
                        a=s.value//10**6; b=e.value//10**6
                        i0=np.searchsorted(en,a,'left'); i1=np.searchsorted(en,b,'left')
                        E,S,_=simpath(en[i0:i1],ex[i0:i1],R[i0:i1],z[i0:i1],sp[i0:i1],f,mo,float(b),True,0.0); res.append((E,S))
                        Ef,Sf,_=simpath(en[i0:i1],ex[i0:i1],R[i0:i1],z[i0:i1],sp[i0:i1],f,mo,float(b),False,0.0); fr.append(Ef)
                    E=np.array([x[0] for x in res]); S=np.array([x[1] for x in res]); m=summ(E,S)
                    rec.update({f'P{H}':m['Pgoal'],f'ruin{H}':m['Pruin'],f'med{H}':np.median(fr),f'p25_{H}':np.percentile(fr,25),f'p75_{H}':np.percentile(fr,75),f'nst{H}':len(E)})
                rows.append(rec)
ra=pd.DataFrame(rows); ra.to_pickle('t3_roll.pkl'); ra.to_csv('t3_roll.csv',index=False)
print(rb.head()); print(ra.head())
