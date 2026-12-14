import pandas as pd, numpy as np
S7=['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT']
RK={s:i for i,s in enumerate(S7)}
H4=4*3600*1000
# reference instant of the pyramid study's windows (birth time of pout/BASE_e4_d730.csv, 2026-12-14); the filler windows
# keep the entries in [NOW0-w days, +97 four-hour bars), exactly as pload.py does
NOW0=1797254250000
def load_s(name,n,risk=0.01,with_adds=False,d0='sout'):
    nn=max(n,1); fr=[]; ar=[]
    runs=[(4,730,None),(734,730,None),(1464,730,None),(704,100,734),(1434,100,1464)]
    for e,d,w in runs:
        x=pd.read_csv(f'{d0}/{name}_e{e}_d{d}.csv'); x=x[(x.strategy=='breakout')&x.symbol.isin(S7)].copy()
        a=pd.read_csv(f'{d0}/{name}_e{e}_d{d}_adds.csv') if (with_adds and n>0) else None
        if w is not None:
            S=NOW0-w*86400000; keep=(x.entry_time_ms>=S)&(x.entry_time_ms<S+97*H4); x=x[keep].copy()
        x['src']=f'e{e}'; fr.append(x)
        if a is not None:
            a=a[(a.strategy=='breakout')&a.symbol.isin(S7)].copy(); a['src']=f'e{e}'
            k=set(zip(x.symbol,x.entry_time_ms,x.first_entry)); a=a[[ (s,t,fe) in k for s,t,fe in zip(a.symbol,a.entry_time_ms,a.first_entry)]]
            ar.append(a)
    d=pd.concat(fr,ignore_index=True)
    d['R']=d.ret/(risk/nn)
    d['entry_t']=pd.to_datetime(d.entry_time_ms,unit='ms'); d['exit_t']=pd.to_datetime(d.exit_time_ms,unit='ms')
    d['hold_h']=(d.exit_time_ms-d.entry_time_ms)/3.6e6
    d['stop_pct']=abs(d.first_entry-d.initial_stop)/d.first_entry
    d['rk']=d.symbol.map(RK); d['m']=d.entry_t.dt.to_period('M'); d['var']=name
    d=d.sort_values(['entry_time_ms','rk']).reset_index(drop=True)
    return (d,pd.concat(ar,ignore_index=True)) if with_adds and n>0 else (d,None)
