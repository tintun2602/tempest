import numpy as np, lib, fam, json
rng=np.random.default_rng(7)
a=lib.load('BTCUSDT',lib.DEV_END); a_eth=lib.load('ETHUSDT',lib.DEV_END)
I=lib.indicators(a); Ie=lib.indicators(a_eth)
reps=[('wick',dict(a=1,b=1,c=2,N=12,mode='with')),('wick',dict(a=1.5,b=1,c=2,N=12,mode='against')),
 ('bands',dict(W=144,mtype='vwap',k=2,s=1,N=12,quiet=1)),('bands',dict(W=48,mtype='ema',k=2,s=1,N=12,quiet=0)),
 ('flush',dict(m=2,q=2,d=0.5,K=3,b=1,c=1.5,N=12)),('passive',dict(sig='brk',par=96,p=0.25,K=3,b=1.5,N=12)),
 ('passive',dict(sig='mom',par=1.5,p=0.25,K=3,b=1.5,N=12)),('grid',dict(a=1,e=0,c=2,N=12)),
 ('imbalance',dict(x=0.3,d=0.5,K=3,b=1,N=12)),('lead',dict(x=1.5,d=0.25,K=3,b=1,N=12))]
def orders(I_,Ie_,name,kw):
    g=getattr(fam,name)
    return g(Ie_,I_,**kw) if name=='lead' else g(I_,**kw)
full=[orders(Ie if n=='lead' else I, I,n,kw) for n,kw in reps]   # lead: ETH as the follower, BTC as leader
ks=rng.integers(40000,I.n5-5,200)   # DEV timestamps only
keys=['bid','ask','btp','bsl','atp','asl','ftpL','ftpS']
bad=0;checked=0
for k in ks:
    n1=5*(int(k)+1)
    It=lib.indicators(a[:,:n1]); Iet=lib.indicators(a_eth[:,:n1])
    for (n,kw),Of in zip(reps,full):
        Ot=orders(Iet if n=='lead' else It,It,n,kw)
        for key in keys:
            x=Of[key][k]; y=Ot[key][k]
            checked+=1
            if not ((np.isnan(x) and np.isnan(y)) or (x==y) or np.isclose(x,y,rtol=1e-9)):
                bad+=1; print('MISMATCH',n,kw,key,k,x,y)
print(json.dumps(dict(timestamps=len(ks),configs=len(reps),comparisons=checked,mismatches=bad)))
# also: entries actually non-NaN in the sample (so the check is not vacuous)
for (n,kw),Of in zip(reps,full):
    print(n,kw,'non-nan at sampled k:',int(sum(~np.isnan(Of['bid'][ks]) | ~np.isnan(Of['ask'][ks]))))
