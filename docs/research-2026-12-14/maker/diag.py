import json,numpy as np,pandas as pd,lib,fam,grids
from runner import World
W=World(lib.DEV_END,lib.DEV_START)
pd.set_option('display.width',250)
best={}
for f in grids.G:
    d=pd.read_csv(f'dev_{f}.csv'); r=d.sort_values('mean',ascending=False).iloc[0]; best[f]=json.loads(r.cfg)
out={}
for f,cfg in best.items():
    gen=getattr(fam,grids.G[f]['gen']); trs,no=W.trades(gen,**grids.kw(f,cfg))
    fr=[]
    for s,df in trs.items():
        d=df.copy(); d['net']=lib.net_bps(df,s); d['gross']=lib.net_bps(df,s,fm=0,ft=0,sc=0); d['sym']=s; fr.append(d)
    d=pd.concat(fr); d=d[(d.je>=W.j0)]
    g=d.groupby('typ').agg(n=('net','size'),net=('net','mean'),gross=('gross','mean'))
    g['share%']=g.n/g.n.sum()*100
    print(f,cfg,'orders',no,'trades',len(d),'gross mean %.2f net %.2f'%(d.gross.mean(),d.net.mean())); print(g.round(2))
    out[f]=dict(cfg=cfg,gross=float(d.gross.mean()),net=float(d.net.mean()),by_type={int(k):{c:float(v) for c,v in row.items()} for k,row in g.iterrows()})
json.dump(out,open('diag_dev.json','w'),indent=1)
