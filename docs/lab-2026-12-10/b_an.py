"""Breadth study tables -> bout/tables.md"""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
import json, glob, numpy as np, pandas as pd
import sload
from sload import NOW0, H4
import simlib_b as sl
from simlib_b import simpath, boot, blocks
SIM='/tmp/claude-0/s/992696304241/scratchpad/labsim'
fl=json.load(open(f'{SIM}/bout/first_last.json')); sets=json.load(open(f'{SIM}/bout/sets.json'))
U7=sets['U7']; UNEW=sets['UNEW']; UOLD=sets['UOLD']; UALLs=sorted(set(U7+UNEW))
runs=[(4,730,None),(734,730,None),(1464,730,None),(704,100,734),(1434,100,1464)]
def load_all(suffix):
    fr=[]
    for f in sorted(glob.glob(f'{SIM}/bout/G??{suffix}_e4_d730.csv'))+([f'{SIM}/bout/U7_e4_d730.csv'] if suffix=='' else []):
        name=f.split('/')[-1].replace('_e4_d730.csv','')
        if suffix=='w' and not name.endswith('w'): continue
        if suffix=='' and name.endswith('w'): continue
        for e,d,w in runs:
            x=pd.read_csv(f'{SIM}/bout/{name}_e{e}_d{d}.csv'); x=x[x.strategy=='breakout'].copy()
            if w is not None:
                S=NOW0-w*86400000; x=x[(x.entry_time_ms>=S)&(x.entry_time_ms<S+97*H4)]
            fr.append(x)
    d=pd.concat(fr,ignore_index=True)
    d['R']=d.ret/0.01; d['entry_t']=pd.to_datetime(d.entry_time_ms,unit='ms'); d['hold_h']=(d.exit_time_ms-d.entry_time_ms)/3.6e6
    d['stop_pct']=abs(d.first_entry-d.initial_stop)/d.first_entry; d['m']=d.entry_t.dt.to_period('M')
    return d
base=load_all(''); wide=load_all('w')
rng=np.random.default_rng(1); perm={s:i for i,s in enumerate(rng.permutation(sorted(set(base.symbol))))}
for d in (base,wide): d['rk']=d.symbol.map(perm)
U7RK={s:i for i,s in enumerate(['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT'])}
def sub(d,syms): return d[d.symbol.isin(syms)].sort_values(['entry_time_ms','rk']).reset_index(drop=True)
# cost levels: 'n' = 5+5 everywhere, 'w' = U7 at 5+5, others 5+15
def with_cost(level,syms):
    if level=='n': d=base
    else: d=pd.concat([base[base.symbol.isin(U7)],wide[~wide.symbol.isin(U7)]],ignore_index=True)
    return sub(d,syms)
SPAN_D=3*730+2*97*4/24; MONTHS=SPAN_D/30.44; YEARS=SPAN_D/365.25
per=[('2020-12-01','2023-01-01'),('2023-01-01','2025-01-01'),('2025-01-01','2027-01-01')]
def stats(d):
    R=d.R.values; w=R[R>0].sum(); l=-R[R<0].sum()
    return dict(n=len(R),win=100*(R>0).mean(),avg=R.mean(),med=np.median(R),pf=w/l if l>0 else np.nan,tot=R.sum(),worst=R.min())
months=pd.period_range('2020-12','2026-12',freq='M'); IDX=np.random.default_rng(11).integers(0,len(months),size=(4000,len(months)))
def avg_ci(d):
    s=d.groupby('m').R.sum().reindex(months).fillna(0).values; n=d.groupby('m').R.count().reindex(months).fillna(0).values
    a=s[IDX].sum(1)/np.maximum(n[IDX].sum(1),1); return np.percentile(a,[2.5,97.5])
out=[]; P=out.append
# ---- symbol lists
P('## 0. Universe\n')
usdc_all=sorted(s for s in fl if s.endswith('USDC') and fl[s])
P(f"USDC-margined perpetuals with 4h files in the public archive: {len(usdc_all)}. Delisted (last 4h month before 2026-11): "+', '.join(f"{s} (last {fl[s][1]})" for s in usdc_all if fl[s][1]<'2026-11')+f". No USDC symbol lacks a USDT twin (checked: all {len(usdc_all)} twins have 4h files; MATICUSDC's twin MATICUSDT is the old MATIC contract).\n")
P('| symbol (USDC) | USDC first month | USDT twin first month | twin last month |'); P('|---|---|---|---|')
for s in usdc_all:
    t=s[:-4]+'USDT'; P(f"| {s} | {fl[s][0]} | {fl[t][0] if fl.get(t) else '-'} | {fl[t][1] if fl.get(t) else '-'} |")
P(f"\n* **U7** ({len(U7)}): {', '.join(U7)}\n* **UNEW** ({len(UNEW)}, tradable USDC coins other than U7, history from the USDT twin): {', '.join(UNEW)}\n* **UOLD** ({len(UOLD)}, every USDT perpetual with 4h history starting before 2022-01, U7 excluded, {len(sets['UOLD_delisted'])} of them delisted: {', '.join(sets['UOLD_delisted'])}); overlap with UNEW: {len(set(UOLD)&set(UNEW))} coins\n* **UALL** = U7 + UNEW ({len(UALLs)})\n")
# ---- T1
def row(lab,d,ncoins):
    s=stats(d); pr=[d[(d.entry_t>=a)&(d.entry_t<b)].R.mean() for a,b in per]; lg=d[d.side=='long'].R.mean(); sh=d[d.side=='short'].R.mean()
    return f"| {lab} | {ncoins} | {s['n']} | {s['n']/MONTHS:.1f} | {s['win']:.1f} | {s['avg']:+.3f} | {s['med']:+.2f} | {s['pf']:.2f} | {s['tot']:+.1f} | {s['tot']/YEARS:+.1f} | {s['worst']:+.1f} | {pr[0]:+.3f} | {pr[1]:+.3f} | {pr[2]:+.3f} | {lg:+.3f} | {sh:+.3f} |"
P('## T1. Per set and cost level (4h / 1d / 96, live rules, RISK 1 %, LEVERAGE 2, five windows)\n')
P('Cost levels: 5+5 = 5 bps fee + 5 bps slippage per fill; 5+15 = 5 bps fee + 15 bps slippage (non-U7 coins only). Signals per month = trades / 73.0 months (a coin counts only while it has history).\n')
P('| set / cost | coins | trades | signals per month | win % | avg R | median R | PF | total R | R / yr | worst | 2020-12..22 | 2023-24 | 2025-26 | long | short |'); P('|'+'---|'*16)
SETS={'U7':U7,'UNEW':UNEW,'UOLD':UOLD,'UALL':UALLs}
for k,syms in SETS.items():
    for lvl in (('n',) if k=='U7' else ('n','w')):
        d=with_cost(lvl,syms); P(row(f"{k} {'5+5' if lvl=='n' else '5+15'}",d,d.symbol.nunique()))
P('\n### Month-block 95 % interval of avg R\n'); P('| set / cost | avg R | 95 % |'); P('|---|---|---|')
for k in ('UNEW','UOLD'):
    for lvl in ('n','w'):
        d=with_cost(lvl,SETS[k]); lo,hi=avg_ci(d); P(f"| {k} {'5+5' if lvl=='n' else '5+15'} | {d.R.mean():+.3f} | [{lo:+.3f}, {hi:+.3f}] |")
P('\n### Distribution over coins (5+5)\n')
for k in ('UNEW','UOLD'):
    d=with_cost('n',SETS[k]); g=d.groupby('symbol').R.agg(['count','sum','mean']); g=g[g['count']>=5]
    g['hist']=[ (pd.Period('2026-11','M')-pd.Period(max(fl[s][0],'2020-12'),'M')).n+1 for s in g.index]
    P(f"**{k}**: {len(g)} coins with at least 5 trades; share with positive total R {100*(g['sum']>0).mean():.0f} %; median coin avg R {g['mean'].median():+.3f}; mean of coin avg R {g['mean'].mean():+.3f}.")
    best=g.sort_values('sum',ascending=False).head(5); worst=g.sort_values('sum').head(5)
    P('Best five by total R (chosen after the fact, descriptive only): '+', '.join(f"{s} {r['sum']:+.1f} R ({int(r['count'])} trades)" for s,r in best.iterrows())+'. Worst five: '+', '.join(f"{s} {r['sum']:+.1f} R ({int(r['count'])})" for s,r in worst.iterrows())+'.')
    bins=[0,24,48,72,200]; labs=['<24','24-47','48-71','72+']
    g['bin']=pd.cut(g['hist'],bins,labels=labs,right=False)
    P('\nAvg R by months of history inside the windows (2020-12..2026-11, max 72):\n'); P('| months of history | coins | trades | pooled avg R | median coin avg R |'); P('|---|---|---|---|---|')
    for b in labs:
        x=g[g.bin==b];
        if len(x): P(f"| {b} | {len(x)} | {int(x['count'].sum())} | {x['sum'].sum()/x['count'].sum():+.3f} | {x['mean'].median():+.3f} |")
    P(f"\nCorrelation of coin avg R with months of history: {np.corrcoef(g['hist'],g['mean'])[0,1]:+.2f}\n")
# ---- T2 clustering
P('## T2. Clustering (UALL, 5+5)\n')
d=with_cost('n',UALLs); dd=d.assign(day=d.entry_t.dt.date)
per_day=dd.groupby('day').size()
alld=pd.date_range('2020-12-10','2026-12-10').date
cnt=per_day.reindex(alld).fillna(0)
P(f"Entries per calendar day across UALL: mean {cnt.mean():.2f}, share of days with none {100*(cnt==0).mean():.0f} %, median {cnt.median():.0f}, p90 {cnt.quantile(.9):.0f}, p99 {cnt.quantile(.99):.0f}, max {int(cnt.max())}. Days with 3 or more entries: {100*(cnt>=3).mean():.0f} %, with 8 or more: {100*(cnt>=8).mean():.1f} %.")
def taken(d,k):
    a=d.sort_values(['entry_time_ms','rk']); op=[]; n=0
    for en,ex in zip(a.entry_time_ms.values,a.exit_time_ms.values):
        op=[x for x in op if x>en]
        if len(op)<k: op.append(ex); n+=1
    return n
P('\n| slots | signals taken | share of all signals | taken per month |'); P('|---|---|---|---|')
for k in (3,5,8,12): t=taken(d,k); P(f"| {k} | {t} | {100*t/len(d):.0f} % | {t/MONTHS:.1f} |")
open(f'{SIM}/bout/tables_a.md','w').write('\n'.join(out)+'\n')
pd.to_pickle((base,wide),f'{SIM}/bout/trades.pkl'); print('part A ok')
