import sys; sys.path.insert(0,'.')
import numpy as np, pandas as pd
from pload import *
vs=[('BASE',0,0,'S0')]+[(f'P{n}_{st}_{r}',n,st,r) for n in (2,3,4) for st in (0.5,1.0,1.5) for r in ('S0','S1','S2')]
V={}; A={}
for name,n,st,r in vs:
    d,a=load_p(name,n,True); V[name]=d; A[name]=a
pd.to_pickle((V,A),'p_data.pkl')
meta={v[0]:v for v in vs}
out=open('pyr_tables.md','w'); P=lambda x='':out.write(x+'\n')
b=V['BASE']; kb=b.set_index(['symbol','side','entry_time_ms'])
# normalisation check
P('## Normalisation check: trades without an add vs the same trade in BASE (symbol, side, entry time)\n')
P('| variant | n | trades with 0 adds | of them present in BASE | max abs R difference | exit time equal | trades in BASE absent here | trades here absent in BASE |'); P('|---|---|---|---|---|---|---|---|')
for name,n,st,r in vs[1:]:
    d=V[name]; no=d[d.adds==0]; j=no.join(kb[['R','exit_time_ms']],on=['symbol','side','entry_time_ms'],rsuffix='_b',how='inner')
    kd=set(zip(d.symbol,d.side,d.entry_time_ms)); kbb=set(kb.index)
    P(f"| {name} | {len(d)} | {len(no)} | {len(j)} | {(j.R-j.R_b).abs().max():.1e} | {100*(j.exit_time_ms==j.exit_time_ms_b).mean():.0f} % | {len(kbb-kd)} | {len(kd-kbb)} |")
def st_(d):
    R=d.sort_values('exit_time_ms').R.values; w=R[R>0].sum(); l=-R[R<0].sum(); run=m=0
    for r_ in R:
        run=run+1 if r_<0 else 0; m=max(m,run)
    q=np.percentile(R,[1,5,10,50,90,99])
    return dict(n=len(R),win=100*(R>0).mean(),avg=R.mean(),med=np.median(R),pf=w/l,tot=R.sum(),ty=R.sum()/6,worst=R.min(),q=q,maxL=m)
per=[('2020-12-01','2023-01-01'),('2023-01-01','2025-01-01'),('2025-01-01','2027-01-01')]
months=pd.period_range('2020-12','2026-12',freq='M'); rng=np.random.default_rng(11); idx=rng.integers(0,len(months),size=(4000,len(months)))
mv={n:V[n].groupby('m').R.sum().reindex(months).fillna(0).values for n in V}
Sx={}
P('\n## T1. Per variant (7 pairs, 4h/96/gate on, keep 15 % from 2.5 %, shifted windows). R in units of the FIRST fill\'s risk (= entry risk f). Name: P<N>_<step ATR>_<stop rule>\n')
P('| variant | n | ≥1 add | all adds | win % | avg R | median R | PF | total R | R/yr | worst | p1 | p5 | p10 | p50 | p90 | p99 | max loss streak |'); P('|'+'---|'*18)
for name,n,st,r in vs:
    d=V[name]; s=st_(d); Sx[name]=s
    a1=(d.adds>=1).mean()*100 if n else 0; a2=(d.adds>=n-1).mean()*100 if n else 0
    P(f"| {name} | {s['n']} | {a1:.0f} % | {a2:.0f} % | {s['win']:.1f} | {s['avg']:+.3f} | {s['med']:+.2f} | {s['pf']:.2f} | {s['tot']:+.1f} | {s['ty']:+.1f} | {s['worst']:+.1f} | "+' | '.join(f'{x:+.2f}' for x in s['q'])+f" | {s['maxL']} |")
P('\n### T1b. Size reached, periods and difference to BASE\n')
P('| variant | avg size multiple of first fill (all trades) | avg among trades with adds | largest | median / p90 / max account multiple at f=0.30 | avg R 2020-12..22 | 2023-24 | 2025-26 | total R minus BASE [95 % month-block] |'); P('|'+'---|'*9)
for name,n,st,r in vs:
    d=V[name]; mult=1+d.adds; acc=mult*0.30/d.stop_pct
    pr=[d[(d.entry_t>=a)&(d.entry_t<b_)].R.mean() for a,b_ in per]
    if name=='BASE': ci='-'
    else:
        x=(mv[name]-mv['BASE'])[idx].sum(1); lo,hi=np.percentile(x,[2.5,97.5]); ci=f"{Sx[name]['tot']-Sx['BASE']['tot']:+.1f} [{lo:+.1f}, {hi:+.1f}]{'*' if lo>0 or hi<0 else ''}"
    am=mult[d.adds>0].mean() if (d.adds>0).any() else 1
    P(f"| {name} | {mult.mean():.2f} | {am:.2f} | {mult.max()} | {acc.median():.1f} / {acc.quantile(.9):.1f} / {acc.max():.1f} | {pr[0]:+.3f} | {pr[1]:+.3f} | {pr[2]:+.3f} | {ci} |")
# liquidation check
M=0.005
P('\n## Step 4. Adds that a lone cross-margin liquidation check would refuse (live rule: refuse when the stop lies beyond the liquidation price)\n')
P('Method: per add, lab notional x s with s = 100 x f x N turns the lab size (risk 1 % / N for the first fill) into the live size at entry risk f; equity = 1 + unrealised P&L of the position at the add price (equity at entry = 1, other positions ignored); liquidation from the mark as in the live `max_add`: liq = mark -/+ (equity - 0.5 % x position value) / quantity, with 0.5 % maintenance as in `futures.rs` (`MAINT_MARGIN`, the brief said 0.4 %; 0.4 % is less strict). Refused when liq is beyond the effective stop at that moment (long: stop <= liq). "Shared": equity divided by (1 + other bot positions open at that moment, capped at max_open - 1), an approximation that ignores the others\' P&L.\n')
P('| variant | adds | refused f=0.30 lone | f=0.30 shared mo2 | f=0.30 shared mo3 | refused f=0.20 lone | f=0.20 mo2 | f=0.20 mo3 | trades with a refused add (f=0.30 mo3) |'); P('|'+'---|'*9)
REF={}
def refuse(d,a,f,n,mo):
    s=100*f*n
    j=a.merge(d[['symbol','entry_time_ms','first_entry','side','exit_time_ms']],on=['symbol','entry_time_ms','first_entry'],how='left',suffixes=('','_t'))
    short=(j.side=='short').values; dirn=np.where(short,-1.0,1.0)
    nb=j.notional_before.values*s; na=j.notional_after.values*s; mark=j.fill.values
    pnl=dirn*nb*(mark/j.entry_before.values-1)
    others=np.zeros(len(j))
    if mo>1:
        ent=d.entry_time_ms.values; ext=d.exit_time_ms.values
        for i,(t,sym,et) in enumerate(zip(j.add_time_ms.values,j.symbol.values,j.entry_time_ms.values)):
            others[i]=min(((ent<t)&(ext>=t)).sum()-1,mo-1)
    eq=(1+pnl)/(1+others)
    qty=na/j.avg_after.values; val=qty*mark
    cush=(eq-M*val)/qty
    liq=np.where(short,mark+cush,mark-cush)
    bad=(cush<=0)|np.where(short,j.stop_after.values>=liq,j.stop_after.values<=liq)
    return bad,j
for name,n,st,r in vs[1:]:
    d=V[name]; a=A[name]; row=[]; 
    for f in (0.30,0.20):
        for mo in (1,2,3):
            bad,j=refuse(d,a,f,n,mo); row.append(bad.sum()); REF[(name,f,mo)]=(bad,j)
    bad,j=REF[(name,0.30,3)]; tw=j[bad].groupby(['symbol','entry_time_ms']).ngroups
    P(f"| {name} | {len(a)} | "+' | '.join(f'{x} ({100*x/len(a):.1f} %)' for x in row)+f" | {tw} |")
pd.to_pickle(REF,'p_ref.pkl')
out.close(); print(open('pyr_tables.md').read())
