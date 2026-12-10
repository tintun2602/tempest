import sys; sys.path.insert(0,'.')
from load import *
t=load_full()
t.to_pickle('lab_trades_all.pkl')
out=open('tables_t1t2.md','w')
def P(x=''): out.write(x+'\n')
def st(d):
    if len(d)==0: return dict(n=0)
    R=d.sort_values('exit_time_ms').R.values
    w=R[R>0].sum(); l=-R[R<0].sum()
    run=m=0
    for r in R:
        run=run+1 if r<0 else 0; m=max(m,run)
    return dict(n=len(R),win=100*(R>0).mean(),avg=R.mean(),med=np.median(R),pf=w/l if l>0 else np.nan,tot=R.sum(),maxL=m,
                p10=np.percentile(R,10),p50=np.percentile(R,50),p90=np.percentile(R,90),hold=d.hold_h.mean()/24)
def row(lbl,d):
    s=st(d)
    if s['n']==0: return f"| {lbl} | 0 |"+" |"*10
    return f"| {lbl} | {s['n']} | {s['win']:.1f} | {s['avg']:+.3f} | {s['med']:+.2f} | {s['pf']:.2f} | {s['tot']:+.1f} | {s['maxL']} | {s['p10']:+.2f} | {s['p50']:+.2f} | {s['p90']:+.2f} | {s['hold']:.1f} |"
H="| set | n | win % | avg R | median R | PF | total R | max loss streak | p10 | p50 | p90 | avg hold d |\n|---|---|---|---|---|---|---|---|---|---|---|---|"
def sub(V,u):
    d=t[t['var']==V]
    return d[d.symbol.isin(S4)] if u==4 else d
P('## T1a. Variant x universe (entry 2020-12-27 .. 2026-12-08, lab, USDT perps, leverage setting 2, risk 1%, R=ret/0.01)'); P(H)
for u in (4,10):
    for V in 'EBA':
        P(row(f'{V} {u}p',sub(V,u)))
P(); P('## T1b. Long / short'); P(H)
for u in (4,10):
    for V in 'EBA':
        d=sub(V,u)
        for s in ('long','short'): P(row(f'{V} {u}p {s}',d[d.side==s]))
P(); P('## T1c. By period (entry date)'); P(H)
per=[('2020-12..2022-12','2020-12-01','2023-01-01'),('2023-01..2024-12','2023-01-01','2025-01-01'),('2025-01..2026-12','2025-01-01','2027-01-01')]
for u in (4,10):
    for V in 'EBA':
        d=sub(V,u)
        for nm,a,b in per: P(row(f'{V} {u}p {nm}',d[(d.entry_t>=a)&(d.entry_t<b)]))
P(); P('## T1d. Per symbol (E and A, all 10 pairs)'); P(H)
for V in 'EA':
    d=t[t['var']==V]
    for s in S10: P(row(f'{V} {s}',d[d.symbol==s]))
P(); P('## Exit reasons (E, 10 pairs)')
P(t[t['var']=='E'].reason.value_counts().to_string())

# T2
py=pd.concat([pd.read_pickle('../swing2/t3_trades.pkl').assign(u=4),pd.read_pickle('../swing2/t10_trades.pkl').assign(u=10)])
lo,hi=pd.Timestamp('2020-12-27'),pd.Timestamp('2026-11-21')
py=py[(py.entry_t>=lo)&(py.entry_t<=hi)]
lt=t[(t.entry_t>=lo)&(t.entry_t<=hi)]
def pstat(R):
    R=np.asarray(R); w=R[R>0].sum(); l=-R[R<0].sum()
    return len(R),100*(R>0).mean(),R.mean(),(w/l if l>0 else np.nan),R.sum()
P(); P('## T2. Lab vs Python study, same variant letter, entry 2020-12-27 .. 2026-11-21'); 
P('| variant | universe | source | n | win % | avg R | PF | total R |\n|---|---|---|---|---|---|---|---|')
for u in (4,10):
    for V in 'ABE':
        for src,d in (('lab',lt[(lt['var']==V)&((lt.symbol.isin(S4)) if u==4 else True)]),('python',py[(py['var']==V)&(py.u==u)&((py.sym.isin(S4)) if u==4 else True)])):
            if len(d)==0: continue
            n,wp,a,pf,tot=pstat(d.R.values)
            P(f'| {V} | {u} | {src} | {n} | {wp:.1f} | {a:+.3f} | {pf:.2f} | {tot:+.1f} |')
# python sym dedup note
P(); P('## T2b. Python vs lab by exit reason (lab E 10p) and python locked count')
out.close()
print(open('tables_t1t2.md').read())
