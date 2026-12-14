import lib,fam,numpy as np,pandas as pd
from runner import World
W=World(lib.DEV_END,lib.DEV_START)
trs,no=W.trades(fam.wick,a=1.0,b=1.0,c=2.0,N=12,mode='both')
for s,df in trs.items():
    df['net']=lib.net_bps(df,s); w=df.nsmallest(3,'net')
    print(s,len(df),no); w=w.assign(t=pd.to_datetime(lib.T0+w.je*60000,unit='ms')); print(w[['t','side','e','x','typ','sd','net']])
    break
r=lib.stats(trs,W.start,W.end,no,detail=True); print(r)
