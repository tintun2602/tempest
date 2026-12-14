import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from fam import *
rng=np.random.default_rng(7)
PAR={'flush':dict(k=2.5,m=1,ts=0.6,rg=0),'fail':dict(N=72,mr=0),'impulse':dict(k=2,m=1.5,rg=0),'leadlag':dict(k=2,z0=0),
 'flow':dict(n=3,z=1.5,mode='abs'),'flow2':dict(n=3,z=1.5,mode='mom'),'chan':dict(N=96,rg=20,tr=2),'pdsweep':dict(mr=0),'compress':dict(M=12)}
def leaky(d,p,ctx=None):   # positive control: peeks at the next bar
    sig=np.zeros(d.n,np.int8); sig[:-1]=np.sign(d.c[1:]-d.c[:-1]); return sig,np.full(d.n,np.nan)
def cmp(a,b):
    return np.array_equal(np.nan_to_num(a,nan=-9e99),np.nan_to_num(b,nan=-9e99))
def check(kind,fn,p,ns=200):
    bad=0; nzs=0
    start=ms('2022-03-01'); end=ms('2022-10-01')
    res=[]
    syms=['ETHUSDT','SOLUSDT','DOGEUSDT','BNBUSDT']
    fullc={s:feats(s,end,start=start) for s in ['BTCUSDT']+syms}
    full={s:fn(fullc[s],p,{'BTC':fullc['BTCUSDT']}) for s in syms}
    for q in range(ns):
        s=syms[q%len(syms)]; n=fullc[s].n
        nz=np.flatnonzero(full[s][0][3000:n-3000]!=0)+3000
        i=int(rng.choice(nz)) if (q%2==1 and len(nz)) else int(rng.integers(3000,n-3000))
        te=int(fullc[s].t[i])+300000
        tr=feats(s,te,start=start); trb=feats('BTCUSDT',te,start=start)
        sg,st=fn(tr,p,{'BTC':trb})
        assert tr.n==i+1, (tr.n,i)
        nzs+=int(full[s][0][i]!=0)
        ok=(sg[i]==full[s][0][i]) and cmp(np.array([st[i]]),np.array([full[s][1][i]]))
        # also compare the last 30 bars to catch near-misses
        ok2=np.array_equal(sg[i-30:i+1],full[s][0][i-30:i+1])
        if not (ok and ok2): bad+=1
    print('  (samples with a nonzero signal:',nzs,')'); return bad
if __name__=='__main__':
    out={}
    todo=[(k,SIGFN[k],PAR[k]) for k in ['flush','fail','impulse','leadlag','chan','pdsweep','compress']]+[('flow-abs',sig_flow,PAR['flow']),('flow-mom',sig_flow,PAR['flow2']),('POSITIVE-CONTROL (leaky)',leaky,{})]
    for name,fn,p in todo:
        t=time.time(); b=check(name,fn,p,int(sys.argv[1]) if len(sys.argv)>1 else 200)
        out[name]=b; print(name,'mismatches out of 200:',b,round(time.time()-t),'s',flush=True)
    json.dump(out,open('/tmp/claude-0/s/992696304241/scratchpad/research/taker/leak.json','w'))
