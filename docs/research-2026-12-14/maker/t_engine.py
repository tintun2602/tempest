# synthetic engine unit tests
import numpy as np, lib
class I: pass
def mk(n5,o,h,l,c):
    a=np.array([o,h,l,c,np.ones_like(o),np.ones_like(o)],float); return a
N=60; n5=N//5
o=np.full(N,100.);h=np.full(N,100.);l=np.full(N,100.);c=np.full(N,100.)
# decision k=1 (bar idx5..9 closes at 10) -> live bars 11..15. bid 99.0 ; tp 100.5; sl 98.
bid=np.full(n5,np.nan);ask=bid.copy();btp=bid.copy();bsl=bid.copy();atp=bid.copy();asl=bid.copy()
bid[1]=99.0;btp[1]=100.5;bsl[1]=98.0
def run(o,h,l,c,nb=4,thr=1e-4):
    Ii=I(); Ii.n5=n5
    return lib.run_pair(Ii,np.array([o,h,l,c,np.ones(N),np.ones(N)]),dict(bid=bid,ask=ask,btp=btp,bsl=bsl,atp=atp,asl=asl,nbars=nb,single=True),0,thr)
# 1) bar 10 touches 98.9 -> should NOT fill (before live). bar 11 touches 99.05 (no through by 1bp: 99*(1-1e-4)=98.9901) -> no fill
l2=l.copy();l2[10]=98.5; l2[11]=98.995
df,n=run(o,h,l2,c); assert len(df)==0,df
# 2) bar 12 low 98.98 fills; bar 14 high 100.6 hits tp
l2=l.copy();l2[12]=98.98; h2=h.copy();h2[14]=100.6
df,n=run(o,h2,l2,c); print(df); assert len(df)==1 and df.typ[0]==0 and df.xj[0]==14
# 3) fill and stop same bar
l2=l.copy();l2[12]=97.5
df,n=run(o,h,l2,c); print(df); assert df.typ[0]==1 and df.je[0]==12==df.xj[0]
# 4) stop and tp same later bar -> stop wins
l2=l.copy();l2[12]=98.9; l2[13]=97.9;h2=h.copy();h2[13]=100.9
df,n=run(o,h2,l2,c); assert df.typ[0]==1 and df.xj[0]==13
# 5) time exit: nb=2 bars -> 10 1m after je=12 -> bar 22
l2=l.copy();l2[12]=98.9
df,n=run(o,h,l2,c,nb=2); assert df.typ[0]==2 and df.xj[0]==22, df
# 6) gap through stop: open 97 at bar 13
l2=l.copy();l2[12]=98.9;o2=o.copy();o2[13]=97.;l2[13]=96.5
df,n=run(o2,h,l2,c); assert df.typ[0]==3 and df.x[0]==97.
# order live only through bar 15 (decision k=2 replaced from 16): bid[2]=nan -> fill at bar 16 impossible
l2=l.copy();l2[16]=98.0
df,n=run(o,h,l2,c); assert len(df)==0
l2=l.copy();l2[15]=98.9
df,n=run(o,h,l2,c); assert len(df)==1 and df.je[0]==15
print('engine ok')
import pandas as pd
d=pd.DataFrame({'side':[0],'e':[100.],'x':[100.5],'typ':[0]}); print(lib.net_bps(d,'BTCUSDT'))
d=pd.DataFrame({'side':[0],'e':[100.],'x':[99.],'typ':[1]}); print(lib.net_bps(d,'BTCUSDT'))
