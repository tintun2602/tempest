import pandas as pd, numpy as np, glob
S10=['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT','LINKUSDT','AVAXUSDT','LTCUSDT']
S4=S10[:4]
def load(L=2):
    fr=[]
    for V in 'EBA':
        for w in (0,730,1460):
            d=pd.read_csv(f'out/{V}_L{L}_w{w}_r1.csv'); d=d[d.strategy=='breakout'].copy()
            d['var']=V; d['win']=w; fr.append(d)
    t=pd.concat(fr,ignore_index=True)
    t['R']=t.ret/0.01
    t['entry_t']=pd.to_datetime(t.entry_time_ms,unit='ms'); t['exit_t']=pd.to_datetime(t.exit_time_ms,unit='ms')
    t['hold_h']=(t.exit_time_ms-t.entry_time_ms)/3.6e6
    t['stop_pct']=abs(t.entry_price-t.initial_stop)/t.entry_price
    t['rk']=t.symbol.map({s:i for i,s in enumerate(S10)})
    return t

H4=4*3600*1000
def load_full(L=2, fill=True):
    t=load(L)
    if not fill: return t
    a=pd.read_csv(f'out/A_L{L}_w0_r1.csv'); end0=int(a[a.reason=='end'].exit_time_ms.max())
    add=[]
    for V in 'EBA':
        for e,w in ((700,730),(1430,1460)):
            d=pd.read_csv(f'out/fill_{V}_L{L}_e{e}.csv'); d=d[d.strategy=='breakout'].copy()
            S=end0-w*86400000+0  # start of newer window = end0 - w days ... (newer window ends at end0-(w-730)d, starts 730d earlier)
            S=end0-w*86400000
            d=d[(d.entry_time_ms>=S)&(d.entry_time_ms<S+97*H4)]
            d['var']=V; d['win']=-e; add.append(d)
    x=pd.concat(add,ignore_index=True)
    x['R']=x.ret/0.01
    x['entry_t']=pd.to_datetime(x.entry_time_ms,unit='ms'); x['exit_t']=pd.to_datetime(x.exit_time_ms,unit='ms')
    x['hold_h']=(x.exit_time_ms-x.entry_time_ms)/3.6e6
    x['stop_pct']=abs(x.entry_price-x.initial_stop)/x.entry_price
    x['rk']=x.symbol.map({s:i for i,s in enumerate(S10)})
    t=pd.concat([t,x],ignore_index=True)
    return t.sort_values(['var','entry_time_ms','rk']).reset_index(drop=True)
