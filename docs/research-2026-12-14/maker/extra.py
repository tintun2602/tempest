import json,numpy as np,lib,fam,grids
from runner import World
W=World(lib.DEV_END,lib.DEV_START)
F=json.load(open('finalists.json'))['finalists']
out=[]
for fd in F:
    f=fd['family'];kw=grids.kw(f,fd['cfg']);gen=getattr(fam,grids.G[f]['gen'])
    trs,no=W.trades(gen,thr=0.0,**kw)
    r=lib.stats(trs,W.start,W.end,no,fm=0,ft=4)
    r2=lib.stats(trs,W.start,W.end,no,fm=0,ft=0,sc=0)
    out.append(dict(family=f,cfg=fd['cfg'],touch_fill_maker0_mean=float(r['mean']),touch_fill_gross=float(r2['mean']),trades=r['trades']))
    print(f,round(r['mean'],2),round(r2['mean'],2),r['trades'])
json.dump(out,open('dev_touchfill_diag.json','w'),indent=1)
# triggered leak check
rng=np.random.default_rng(11)
a=lib.load('BTCUSDT',lib.DEV_END); I=lib.indicators(a)
reps=[('flush',dict(m=2,q=2,d=0.5,K=3,b=1,c=1.5,N=12)),('passive',dict(sig='brk',par=48,p=0.25,K=3,b=1.5,N=12)),('passive',dict(sig='mom',par=1.5,p=0.25,K=3,b=1.5,N=12)),('imbalance',dict(x=0.5,d=0.5,K=3,b=1,N=12))]
bad=0;cmp_=0;nks=0
for n,kw in reps:
    O=getattr(fam,n)(I,**kw)
    trig=np.where(~np.isnan(O['bid'])|~np.isnan(O['ask']))[0]; trig=trig[(trig>40000)]
    ks=rng.choice(trig,50,replace=False)
    for k in ks:
        It=lib.indicators(a[:,:5*(int(k)+1)]); Ot=getattr(fam,n)(It,**kw); nks+=1
        for key in ('bid','ask','btp','bsl','atp','asl'):
            x=O[key][k];y=Ot[key][k];cmp_+=1
            if not((np.isnan(x) and np.isnan(y)) or np.isclose(x,y,rtol=1e-9)): bad+=1;print('MISMATCH',n,key,k,x,y)
print(json.dumps(dict(triggered_timestamps=nks,comparisons=cmp_,mismatches=bad)))
