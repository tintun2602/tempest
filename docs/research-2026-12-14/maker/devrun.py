import sys,json,time,numpy as np,pandas as pd
import lib,fam,grids
from runner import World
W=World(lib.DEV_END,lib.DEV_START)
fams=sys.argv[1:] or list(grids.G)
for f in fams:
    gen=getattr(fam,grids.G[f]['gen']); rows=[]; t=time.time()
    for cfg in grids.configs(f):
        trs,no=W.trades(gen,**grids.kw(f,cfg))
        r=lib.stats(trs,W.start,W.end,no,detail=True)
        row=dict(family=f,cfg=json.dumps(cfg))
        if r is None: row['trades']=0; rows.append(row); continue
        row.update({k:v for k,v in r.items() if k not in('per_pair','per_year')})
        row['per_pair']=json.dumps(r['per_pair']); row['per_year']=json.dumps(r['per_year'])
        for tag,(fm,ft) in {'m0':(0,4),'t5':(2,5)}.items():
            r2=lib.stats(trs,W.start,W.end,no,fm=fm,ft=ft)
            row['mean_'+tag]=r2['mean']; row['t_'+tag]=r2['t']
        rows.append(row)
    pd.DataFrame(rows).to_csv(f'dev_{f}.csv',index=False); print(f,len(rows),time.time()-t,flush=True)
