import sys; sys.path.insert(0,'.')
import pandas as pd, numpy as np
from simlib import *
S4=['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT']; S10=S4+['SOLUSDT','DOGEUSDT','ADAUSDT','LINKUSDT','AVAXUSDT','LTCUSDT']
H4=4*3600*1000
a=pd.read_csv('out/A_L2_w0_r1.csv'); end0=int(a[a.reason=='end'].exit_time_ms.max())
names=['E','B','K50_5','K50_7.5','K50_10','K50_15','K33_2.5','K33_5','K33_10','K25_2.5','K25_5','K25_10']
def one(n):
    fr=[]
    for w in (0,730,1460):
        d=pd.read_csv(f'kout/{n}_w{w}.csv'); fr.append(d)
    for e,w in ((700,730),(1430,1460)):
        d=pd.read_csv(f'kout/{n}_fill{e}.csv'); S=end0-w*86400000
        fr.append(d[(d.entry_time_ms>=S)&(d.entry_time_ms<S+97*H4)])
    d=pd.concat(fr,ignore_index=True); d=d[d.strategy=='breakout'].copy()
    d['var']=n; d['R']=d.ret/0.01
    d['entry_t']=pd.to_datetime(d.entry_time_ms,unit='ms'); d['hold_h']=(d.exit_time_ms-d.entry_time_ms)/3.6e6
    d['stop_pct']=abs(d.entry_price-d.initial_stop)/d.entry_price
    d['rk']=d.symbol.map({s:i for i,s in enumerate(S10)})
    sg=np.where(d.side=='long',1.0,-1.0); d['xg']=sg*(d.exit_price/d.entry_price-1)
    d['m']=d.entry_t.dt.to_period('M')
    return d.sort_values(['entry_time_ms','rk']).reset_index(drop=True)
T={n:one(n) for n in names}
pd.to_pickle(T,'k_trades.pkl')
out=open('keep_tables.md','w')
def P(x=''): out.write(x+'\n')
def st(d):
    R=d.sort_values('exit_time_ms').R.values; w=R[R>0].sum(); l=-R[R<0].sum(); run=m=0
    for r in R:
        run=run+1 if r<0 else 0; m=max(m,run)
    return dict(n=len(R),win=100*(R>0).mean(),avg=R.mean(),med=np.median(R),pf=w/l,tot=R.sum(),maxL=m,p10=np.percentile(R,10),p50=np.percentile(R,50),p90=np.percentile(R,90),hold=d.hold_h.mean()/24)
per=[('2020-12..2022-12','2020-12-01','2023-01-01'),('2023-01..2024-12','2023-01-01','2025-01-01'),('2025-01..2026-12','2025-01-01','2027-01-01')]
P('## T1 (4 pairs, breakout, entries 2020-12-27..2026-12-08)\n')
P('| variant | n | win % | avg R | median R | PF | total R | max loss streak | p10 | p50 | p90 | hold d | avg R 20-22 | avg R 23-24 | avg R 25-26 | total R 20-22 | total R 23-24 | total R 25-26 | avg R long | avg R short |'); P('|'+'---|'*20)
S={}
for n in names:
    d=T[n]; s=st(d); S[n]=s
    pp=[d[(d.entry_t>=a_)&(d.entry_t<b_)].R for _,a_,b_ in per]
    P(f"| {n} | {s['n']} | {s['win']:.1f} | {s['avg']:+.3f} | {s['med']:+.2f} | {s['pf']:.2f} | {s['tot']:+.1f} | {s['maxL']} | {s['p10']:+.2f} | {s['p50']:+.2f} | {s['p90']:+.2f} | {s['hold']:.1f} | "+' | '.join(f'{x.mean():+.3f} ({len(x)})' for x in pp)+' | '+' | '.join(f'{x.sum():+.1f}' for x in pp)+f" | {d[d.side=='long'].R.mean():+.3f} | {d[d.side=='short'].R.mean():+.3f} |")
# T2
months=pd.period_range('2020-12','2026-12',freq='M'); rng=np.random.default_rng(11); NB=4000
idx=rng.integers(0,len(months),size=(NB,len(months)))
agg={}
for n in names:
    g=T[n].groupby('m').R.agg(['sum','count']).reindex(months).fillna(0); agg[n]=(g['sum'].values,g['count'].values)
def boot_diff(a,b):
    sa,ca=agg[a]; sb,cb=agg[b]
    ta=sa[idx].sum(1); tb=sb[idx].sum(1); ma=ta/ca[idx].sum(1); mb=tb/cb[idx].sum(1)
    pa=[np.percentile(x,[2.5,97.5]) for x in (ma-mb,ta-tb)]
    return pa
P('\n## T2 month-block bootstrap (4000 resamples of 73 calendar months), 95% CI of difference\n')
P('| variant | avg R minus E | total R minus E | avg R minus B | total R minus B | point: total R diff vs E / vs B | point avg diff vs E / vs B |'); P('|---|---|---|---|---|---|---|')
for n in names:
    cells=[]
    for ref in ('E','B'):
        if n==ref: cells+=['-','-']; continue
        (ca,ct)=boot_diff(n,ref); cells+=[f'[{ca[0]:+.3f}, {ca[1]:+.3f}]',f'[{ct[0]:+.1f}, {ct[1]:+.1f}]']
    P(f"| {n} | {cells[0]} | {cells[1]} | {cells[2]} | {cells[3]} | {S[n]['tot']-S['E']['tot']:+.1f} / {S[n]['tot']-S['B']['tot']:+.1f} | {S[n]['avg']-S['E']['avg']:+.3f} / {S[n]['avg']-S['B']['avg']:+.3f} |")
# overlap with B / E
P('\n### Trade overlap (share of the variant\'s trades that also exist in B / E with identical symbol, side, entry time)\n'); P('| variant | n | in B | in E | exit-time identical to B |'); P('|---|---|---|---|---|')
key=lambda d:set(zip(d.symbol,d.side,d.entry_time_ms)); kb=key(T['B']); ke=key(T['E'])
bx=T['B'].set_index(['symbol','side','entry_time_ms']).exit_time_ms
for n in names:
    d=T[n]; k=list(zip(d.symbol,d.side,d.entry_time_ms))
    inb=np.mean([x in kb for x in k]); ine=np.mean([x in ke for x in k])
    same=np.mean([ (x in kb) and bx.loc[x]==e for x,e in zip(k,d.exit_time_ms)])
    P(f'| {n} | {len(d)} | {100*inb:.0f} % | {100*ine:.0f} % | {100*same:.0f} % |')
# T4
P('\n## T4 winners only (R>0 and peak gain>0): exit price gain / best price gain before the exit bar\n'); P('| variant | winners | median share | mean share | mean share capped at 1 | share of winners with share>1 | median best gain % | median exit gain % |'); P('|---|---|---|---|---|---|---|---|')
for n in names:
    d=T[n]; w=d[(d.R>0)&(d.peak_gain>0)].copy(); sh=w.xg/w.peak_gain
    P(f'| {n} | {len(w)} | {sh.median():.2f} | {sh.mean():.2f} | {sh.clip(upper=1).mean():.2f} | {100*(sh>1).mean():.0f} % | {100*w.peak_gain.median():.1f} | {100*w.xg.median():.1f} |')
# T3
SLOT=31*86400000.0; NP=2000
FS=[0.10,0.15,0.20,0.25,0.30]
res={}
P('\n## T3 sizing (start 65, goal 1000, ruin <12, max_open 2, 4 pairs; same draws for all variants). Cell: P(goal)/P(ruin) in %, median final equity (run without goal stop)\n')
for pn,(m0,m1) in {'all 2021-01..2026-11':('2021-01','2026-11'),'2023-01..2026-11':('2023-01','2026-11')}.items():
    rg=np.random.default_rng(12345); ms=pd.period_range(m0,m1,freq='M'); draws=rg.integers(0,len(ms),size=(NP,24)).astype(np.int64)
    P(f'\n**pool {pn}, 24 months**\n'); P('| variant | '+' | '.join(f'f={int(f*100)}%' for f in FS)+' |'); P('|---|'+'---|'*len(FS))
    for n in names:
        dd=T[n].assign(**{'var':n}); d=prep(dd,n,4,S4); bl=blocks(d,ms); row=[]
        for f in FS:
            E,Sx,_=boot(*bl,draws,24,SLOT,f,2,True,0.0); Ef,_,_=boot(*bl,draws,24,SLOT,f,2,False,0.0); m=summ(E,Sx)
            res[(pn,n,f)]=m; row.append(f"{100*m['Pgoal']:.0f}/{100*m['Pruin']:.0f} {np.median(Ef):.0f}")
        P(f'| {n} | '+' | '.join(row)+' |')
P('\n**Rolling starts (first of each month, windows fitting before 2026-12-01; 24m: 48 starts, 12m: 60), max_open 2**\n'); P('| variant | 24m f=15 | 24m f=20 | 24m f=25 | 12m f=15 | 12m f=20 | 12m f=25 |'); P('|---|---|---|---|---|---|---|')
starts=pd.date_range('2021-01-01','2025-12-01',freq='MS'); DE=pd.Timestamp('2026-12-01'); roll={}
for n in names:
    d=prep(T[n].assign(**{'var':n}),n,4,S4); en=d.en.values.astype(float); ex=d.ex.values.astype(float); R=d.R.values; z=np.zeros(len(d)); sp=d.stop_pct.values; row=[]
    for H in (24,12):
        for f in (0.15,0.20,0.25):
            r=[];fe=[]
            for s in starts:
                e=s+pd.DateOffset(months=H)
                if e>DE: continue
                i0=np.searchsorted(en,s.value//10**6); i1=np.searchsorted(en,e.value//10**6)
                E,St,_=simpath(en[i0:i1],ex[i0:i1],R[i0:i1],z[i0:i1],sp[i0:i1],f,2,float(e.value//10**6),True,0.0); r.append((E,St))
                Ef,_,_=simpath(en[i0:i1],ex[i0:i1],R[i0:i1],z[i0:i1],sp[i0:i1],f,2,float(e.value//10**6),False,0.0); fe.append(Ef)
            St=np.array([x[1] for x in r]); roll[(n,H,f)]=((St==1).mean(),(St==2).mean(),np.median(fe)); row.append(f"{100*(St==1).mean():.0f}/{100*(St==2).mean():.0f} {np.median(fe):.0f}")
    P(f'| {n} | '+' | '.join(row)+' |')
# T5
P('\n## T5 summary sorted by total R\n'); P('| variant | total R | avg R | PF | win % | P(goal)/P(ruin) f=20, 24m all months | same, 2023+ pool | realised share of best gain (median / mean) |'); P('|---|---|---|---|---|---|---|---|')
for n in sorted(names,key=lambda n:-S[n]['tot']):
    d=T[n]; w=d[(d.R>0)&(d.peak_gain>0)]; sh=w.xg/w.peak_gain; a1=res[('all 2021-01..2026-11',n,0.20)]; a2=res[('2023-01..2026-11',n,0.20)]
    P(f"| {n} | {S[n]['tot']:+.1f} | {S[n]['avg']:+.3f} | {S[n]['pf']:.2f} | {S[n]['win']:.1f} | {100*a1['Pgoal']:.0f}/{100*a1['Pruin']:.0f} | {100*a2['Pgoal']:.0f}/{100*a2['Pruin']:.0f} | {sh.median():.2f} / {sh.mean():.2f} |")
out.close(); print(open('keep_tables.md').read())
