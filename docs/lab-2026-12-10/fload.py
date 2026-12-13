import pandas as pd, numpy as np, subprocess, os
S10=['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT','LINKUSDT','AVAXUSDT','LTCUSDT']; S4=S10[:4]
IVMS={'1h':3600000,'2h':7200000,'4h':14400000}
cfgs=[l.split() for l in open('configs.txt').read().strip().split('\n')]
def birth(f): return int(subprocess.check_output(['stat','-c','%W',f]).decode())*1000
def load_cfg(name,iv,bars):
    ms=IVMS[iv]; fr=[]
    def rd(e,d):
        f=f'fout/{name}_e{e}_d{d}.csv'; x=pd.read_csv(f); return f,x[x.strategy=='breakout'].copy()
    for e in (3,733,1463):
        f,x=rd(e,730); x['src']=f'w{e}'; fr.append(x)
    f0=f'fout/{name}_e3_d730.csv'; now0=birth(f0)
    j0=max(int(bars),34)
    for e,w in ((703,733),(1433,1463)):
        f,x=rd(e,100); S=now0-w*86400000
        x=x[(x.entry_time_ms>=S)&(x.entry_time_ms<S+(j0+1)*ms)].copy(); x['src']=f'fill{e}'; fr.append(x)
    d=pd.concat(fr,ignore_index=True)
    d['R']=d.ret/0.01
    d['entry_t']=pd.to_datetime(d.entry_time_ms,unit='ms'); d['exit_t']=pd.to_datetime(d.exit_time_ms,unit='ms')
    d['hold_h']=(d.exit_time_ms-d.entry_time_ms)/3.6e6
    d['stop_pct']=abs(d.entry_price-d.initial_stop)/d.entry_price
    d['cost_R']=0.0020/d.stop_pct
    d['rk']=d.symbol.map({s:i for i,s in enumerate(S10)}); d['m']=d.entry_t.dt.to_period('M')
    d['var']=name
    return d.sort_values(['entry_time_ms','rk']).reset_index(drop=True)
