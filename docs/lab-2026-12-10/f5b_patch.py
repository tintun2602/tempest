s=open('f5_an.py').read()
a=s.index("ROWS={"); b=s.index("SPAN_D=")
new='''import sload, os
CFGS=[f'{p}{iv}{t}{g}' for p in 'MP' for iv in ('5','15') for t in ('d','h4','h1') for g in (('','n') if p=='M' else ('',))]
DESC={}
for c in CFGS:
    iv='5m' if c[1]=='5' else '15m'
    core=c[2:-1] if c.endswith('n') else c[2:]
    t={'d':'1d','h4':'4h','h1':'1h'}[core] if c[1]=='5' else {'d':'1d','h4':'4h','h1':'1h'}[core]
    DESC[c]=('MR ' if c[0]=='M' else 'PB ')+iv+'/'+t+(' no 1h gate' if c.endswith('n') else '')
DESC['F0']='BREAKOUT 4h/1d (base)'; DESC['F1']='BREAKOUT 5m/1d (live now)'
ROWS={'F0':DESC['F0'],'F1':DESC['F1']}
for c in CFGS: ROWS[c]=DESC[c]
def load_x(name,strat,risk,d0):
    fr=[]
    runs=[(4,730,None),(734,730,None),(1464,730,None),(704,100,734),(1434,100,1464)]
    for e,d,w in runs:
        x=pd.read_csv(f'{d0}/{name}_e{e}_d{d}.csv'); x=x[(x.strategy==strat)&x.symbol.isin(S7)].copy()
        if w is not None:
            S=sload.NOW0-w*86400000; x=x[(x.entry_time_ms>=S)&(x.entry_time_ms<S+97*H4)].copy()
        fr.append(x)
    d=pd.concat(fr,ignore_index=True); d['R']=d.ret/risk
    d['entry_t']=pd.to_datetime(d.entry_time_ms,unit='ms'); d['exit_t']=pd.to_datetime(d.exit_time_ms,unit='ms'); d['hold_h']=(d.exit_time_ms-d.entry_time_ms)/3.6e6
    d['stop_pct']=abs(d.first_entry-d.initial_stop)/d.first_entry; d['rk']=d.symbol.map(RK); d['m']=d.entry_t.dt.to_period('M')
    return d.sort_values(['entry_time_ms','rk']).reset_index(drop=True)
def rname(c): return c+'r' if os.path.exists(f'fout5b/{c}r_e4_d730.csv') else c
RISK={}; D={}
for r in ROWS:
    for cs in ('','h','z'):
        if r in ('F0','F1'): D[r+cs]=load_s(r+cs,0,0.01,False,'fout5')[0]; RISK[r]=0.01
        else:
            rn=rname(r); strat='mean_reversion' if r[0]=='M' else 'trend_pullback'; rk=0.0025 if rn.endswith('r') else 0.01
            D[r+cs]=load_x(rn+cs,strat,rk,'fout5b'); RISK[r]=rk
'''
s=s[:a]+new+s[b:]
s=s.replace("capn=int(((0.0025 if r in ('F3','F7') else 0.01)/d.stop_pct>1.9).sum()); capold=int((0.01/d.stop_pct>1.9).sum())","capn=int((RISK[r]/d.stop_pct>1.9).sum()); capold=int((0.01/d.stop_pct>1.9).sum())")
s=s.replace("RISK 1 % (F3 and F7 at RISK 0.25 % because their tight stops exceeded the 1.9x notional cap at 1 %; R = ret / risk in both cases);","RISK 1 % (rows with a trade above the 1.9x notional cap at 1 % were rerun at 0.25 %, see column cap; R = ret / risk);")
s=s.replace("fout5/tables.md","fout5b/tables.md").replace("fout5/f5.pkl","fout5b/f5.pkl")
open('f5b_an.py','w').write(s)
