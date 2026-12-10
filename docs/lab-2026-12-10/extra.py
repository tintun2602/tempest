import sys; sys.path.insert(0,'.')
from load import *
t=pd.read_pickle('lab_trades_all.pkl'); out=open('tables_extra.md','w')
def P(x=''): out.write(x+'\n'); print(x)
t['m']=t.entry_t.dt.to_period('M')
rng=np.random.default_rng(7)
months=sorted(t.m.unique())
def ci(V,u,V2=None):
    def grp(V):
        d=t[t['var']==V]
        if u==4: d=d[d.symbol.isin(S4)]
        g=d.groupby('m').R.agg(['sum','count']).reindex(months).fillna(0); return g['sum'].values,g['count'].values
    s,c=grp(V)
    if V2: s2,c2=grp(V2)
    res=[]
    for _ in range(4000):
        i=rng.integers(0,len(months),len(months))
        m=s[i].sum()/c[i].sum()
        if V2: m-= s2[i].sum()/c2[i].sum()
        res.append(m)
    return np.percentile(res,[2.5,50,97.5])
P('## Month-block bootstrap 95% CI of avg R per trade (4000 resamples of calendar months)\n')
P('| set | avg R | 95% CI |\n|---|---|---|')
for u in (4,10):
    for V in 'EBA':
        d=t[t['var']==V]; d=d[d.symbol.isin(S4)] if u==4 else d
        c=ci(V,u); P(f'| {V} {u}p | {d.R.mean():+.3f} | [{c[0]:+.3f}, {c[2]:+.3f}] |')
for u in (4,10):
    for a,b in (('A','E'),('B','E'),('A','B')):
        c=ci(a,u,b); P(f'| {a} minus {b}, {u}p | | [{c[0]:+.3f}, {c[2]:+.3f}] |')
# signal-exit ablation on main windows only
P('\n## Signal-exit ablation (LAB_NO_SIGNAL_EXIT=1), main windows only (no gap fillers), 10 pairs\n')
P('| variant | signal exit | n | win % | avg R | PF | total R | avg hold d |\n|---|---|---|---|---|---|---|---|')
for V in 'EA':
    for lbl in ('on','off'):
        if lbl=='on': d=t[(t['var']==V)&(t.win>=0)]
        else:
            d=pd.concat([pd.read_csv(f'out/nx_{V}_L2_w{w}.csv') for w in (0,730,1460)]); d=d[d.strategy=='breakout'].copy()
            d['R']=d.ret/0.01; d['hold_h']=(d.exit_time_ms-d.entry_time_ms)/3.6e6
        R=d.R.values; P(f'| {V} | {lbl} | {len(d)} | {100*(R>0).mean():.1f} | {R.mean():+.3f} | {R[R>0].sum()/-R[R<0].sum():.2f} | {R.sum():+.1f} | {d.hold_h.mean()/24:.1f} |')
P('\nExit signal share: '+str((t[t['var']=="E"].reason=="signal").mean().round(3))+' of E trades (10p); signal-exit avg R E: '+str(t[(t['var']=="E")&(t.reason=="signal")].R.mean().round(3))+', stop-exit avg R E: '+str(t[(t['var']=="E")&(t.reason=="stop")].R.mean().round(3)))
P('A: signal share '+str((t[t['var']=="A"].reason=="signal").mean().round(3))+', signal avg R '+str(t[(t['var']=="A")&(t.reason=="signal")].R.mean().round(3))+', stop avg R '+str(t[(t['var']=="A")&(t.reason=="stop")].R.mean().round(3)))
# trades per window
P('\n## Trades per window (E,B,A; incl. gap fillers as win<0)\n'); P(t.groupby(['var','win']).size().unstack().to_string())
P('\nstop_pct (initial stop distance / entry), E: '+str(t[t['var']=='E'].stop_pct.describe().round(4).to_dict()))
out.close()
