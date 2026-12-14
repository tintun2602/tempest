import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from run_dev4 import *
rng=np.random.default_rng(11)
start=ms('2022-03-01'); end=ms('2022-10-01')
# OI flush
res={}
syms=['ETHUSDT','SOLUSDT','DOGEUSDT','BNBUSDT']
full={s:add_oi(feats(s,end,start=start),end) for s in syms}
p=dict(k=3.5,zo=1.5,w=3,rg=0)
F={s:sig_flush_oi(full[s],p) for s in syms}
bad=0;nzs=0
for q in range(200):
    s=syms[q%4]; n=full[s].n; nz=np.flatnonzero(F[s][0][3000:n-3000]!=0)+3000
    i=int(rng.choice(nz)) if (q%2==1 and len(nz)) else int(rng.integers(3000,n-3000))
    te=int(full[s].t[i])+300000
    tr=add_oi(feats(s,te,start=start),te); sg,st=sig_flush_oi(tr,p)
    ok=sg[i]==F[s][0][i] and np.array_equal(sg[i-30:i+1],F[s][0][i-30:i+1]); nzs+=int(F[s][0][i]!=0); bad+=(not ok)
print('flush+OI mismatches out of 200:',bad,'(nonzero signal samples',nzs,')')
res['flush_oi']=bad
# F8 cross-section: rank at close of bar i from truncated arrays vs full
from run_dev3 import xs_prepare
def xs_state(Cc,SG,i,L): 
    lr=Cc[i]/Cc[i-L]-1; return np.argsort(lr), lr/(SG[i]*np.sqrt(L))
fullf=[feats(s,end,start=start) for s in SYMS]
idx=fullf[0].t
for f in fullf: assert len(f.t)==len(idx) or True
idx=fullf[0].t
for f in fullf[1:]: idx=np.intersect1d(idx,f.t)
Cf=np.column_stack([pd.Series(f.c,index=f.t).reindex(idx).values for f in fullf]); Sf=np.column_stack([pd.Series(f.sigma,index=f.t).reindex(idx).values for f in fullf])
bad=0
for q in range(200):
    i=int(rng.integers(3000,len(idx)-3000)); te=int(idx[i])+300000; L=[1,3,12,36][q%4]
    tf=[feats(s,te,start=start) for s in SYMS]; ix=tf[0].t
    for f in tf[1:]: ix=np.intersect1d(ix,f.t)
    Ct=np.column_stack([pd.Series(f.c,index=f.t).reindex(ix).values for f in tf]); St=np.column_stack([pd.Series(f.sigma,index=f.t).reindex(ix).values for f in tf])
    a=xs_state(Cf,Sf,i,L); b=xs_state(Ct,St,len(ix)-1,L)
    assert ix[-1]==idx[i]
    ok=np.array_equal(a[0],b[0]) and np.allclose(a[1],b[1],equal_nan=True)
    bad+=(not ok)
print('cross-section ranks mismatches out of 200:',bad); res['xs']=bad
json.dump(res,open(HERE+'leak2.json','w'))
