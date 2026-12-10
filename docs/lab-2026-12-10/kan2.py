import sys; sys.path.insert(0,'.')
import pandas as pd, numpy as np
exec(open('kan.py').read().split("T={n:one(n) for n in names}")[0])
shares=[0,10,15,20,25,33,40,45,50]
nm={0:'B',10:'K10_2.5',15:'K15_2.5',20:'K20_2.5',25:'K25_2.5',33:'K33_2.5',40:'K40_2.5',45:'K45_2.5',50:'E'}
T={s:one(nm[s]) for s in shares}
def st(d):
    R=d.sort_values('exit_time_ms').R.values; w=R[R>0].sum(); l=-R[R<0].sum(); run=m=0
    for r in R:
        run=run+1 if r<0 else 0; m=max(m,run)
    return dict(n=len(R),win=100*(R>0).mean(),avg=R.mean(),pf=w/l,tot=R.sum(),maxL=m)
per=[('2020-12-01','2023-01-01'),('2023-01-01','2025-01-01'),('2025-01-01','2027-01-01')]
bx=T[0].set_index(['symbol','side','entry_time_ms']).exit_time_ms
out=open('keep2_tables.md','w'); P=lambda x='':out.write(x+'\n')
# sizing
SLOT=31*86400000.0; NP=2000; res={}
for pn,(m0,m1) in {'all':('2021-01','2026-11'),'2023+':('2023-01','2026-11')}.items():
    rg=np.random.default_rng(12345); ms=pd.period_range(m0,m1,freq='M'); draws=rg.integers(0,len(ms),size=(NP,24)).astype(np.int64)
    for s in shares:
        d=prep(T[s].assign(**{'var':'x'}),'x',4,S4); bl=blocks(d,ms)
        E_,S_,_=boot(*bl,draws,24,SLOT,0.20,2,True,0.0); m=summ(E_,S_); res[(pn,s)]=(m['Pgoal'],m['Pruin'])
P('## Share sweep at threshold 2.5 % (4 pairs)\n')
P('| keep share | n | win % | avg R | PF | total R | max loss streak | exits differing from B | total R 20-22 | 23-24 | 25-26 | P(goal)/P(ruin) f=20 24m all | 2023+ |'); P('|'+'---|'*13)
S={}
for s in shares:
    d=T[s]; x=st(d); S[s]=x
    k=list(zip(d.symbol,d.side,d.entry_time_ms)); same=np.mean([(q in bx.index) and bx.loc[q]==e for q,e in zip(k,d.exit_time_ms)])
    pt=[d[(d.entry_t>=a)&(d.entry_t<b)].R.sum() for a,b in per]
    P(f"| {s} ({nm[s]}) | {x['n']} | {x['win']:.1f} | {x['avg']:+.3f} | {x['pf']:.2f} | {x['tot']:+.1f} | {x['maxL']} | {100*(1-same):.0f} % | {pt[0]:+.1f} | {pt[1]:+.1f} | {pt[2]:+.1f} | {100*res[('all',s)][0]:.0f}/{100*res[('all',s)][1]:.0f} | {100*res[('2023+',s)][0]:.0f}/{100*res[('2023+',s)][1]:.0f} |")
months=pd.period_range('2020-12','2026-12',freq='M'); rng=np.random.default_rng(11); idx=rng.integers(0,len(months),size=(4000,len(months)))
ms_={s:T[s].groupby('m').R.sum().reindex(months).fillna(0).values for s in shares}
P('\n### 95 % month-block interval of total R difference (4000 resamples)\n'); P('| share | minus B | minus E | point vs B / vs E |'); P('|---|---|---|---|')
for s in (10,15,20,40,45):
    cs=[]
    for ref in (0,50):
        dd=(ms_[s]-ms_[ref])[idx].sum(1); lo,hi=np.percentile(dd,[2.5,97.5]); cs.append(f'[{lo:+.1f}, {hi:+.1f}]')
    P(f"| {s} | {cs[0]} | {cs[1]} | {S[s]['tot']-S[0]['tot']:+.1f} / {S[s]['tot']-S[50]['tot']:+.1f} |")
P('\n### Trades choked early (proxy; first-reach time of 2.5 % is not in the CSV)\n')
P('Proxy A: reason=stop, best gain >= 2.5 %, hold <= 8 h (exit within 2 bars of entry). Proxy B: stop exits whose price gain is within 0.3 pp of share x best gain (exited at the keep level), best gain >= 2.5 %, and that gain below 0.8 x best gain... counted as keep-stop exits (cannot say when the 2.5 % was first reached).\n')
P('| share | proxy A | proxy B: keep-level exits | of which winners (R>0) |'); P('|---|---|---|---|')
for s in shares[1:]:
    d=T[s]; f=s/100
    a=((d.reason=='stop')&(d.peak_gain>=0.025)&(d.hold_h<=8.1)).sum()
    b=d[(d.reason=='stop')&(d.peak_gain>=0.025)&((d.xg-f*d.peak_gain).abs()<=0.003)]
    P(f'| {s} | {a} | {len(b)} | {(b.R>0).sum()} |')
d=T[0]; P(f"| 0 (B) | {((d.reason=='stop')&(d.peak_gain>=0.025)&(d.hold_h<=8.1)).sum()} | - | - |")
out.close(); print(open('keep2_tables.md').read())
