import json,numpy as np,pandas as pd,lib,fam,grids
from runner import World
F=json.load(open('finalists.json'))['finalists']
periods={'DEV':(lib.DEV_START,lib.DEV_END),'TEST':(lib.TEST_START,lib.TEST_END)}
res=[]
for pname,(st,en) in periods.items():
    W=World(en,st)   # TEST data is loaded here for the first time, after finalists.json was written
    for fdef in F:
        f=fdef['family']; cfg=fdef['cfg']; gen=getattr(fam,grids.G[f]['gen']); kw=grids.kw(f,cfg)
        trs,no=W.trades(gen,**kw)
        trsh,noh=W.trades(gen,thr=2e-4,**kw)
        row=dict(family=f,cfg=cfg,period=pname)
        row['base']=lib.stats(trs,st,en,no,detail=True)
        row['maker0']=lib.stats(trs,st,en,no,fm=0,ft=4)
        row['taker5']=lib.stats(trs,st,en,no,fm=2,ft=5)
        row['stress']=lib.stats(trs,st,en,no,fm=2,ft=4,sc=1.5)
        row['harsh']=lib.stats(trsh,st,en,noh,fm=2,ft=4,drop_top=0.30)
        row['gross']=lib.stats(trs,st,en,no,fm=0,ft=0,sc=0)
        res.append(row)
def conv(o):
    if isinstance(o,(np.floating,)): return float(o)
    if isinstance(o,(np.integer,)): return int(o)
    return str(o)
json.dump(res,open('final_results.json','w'),default=conv,indent=1)
print('done',len(res))
