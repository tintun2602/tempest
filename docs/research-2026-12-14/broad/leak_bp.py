import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/broad')
import fams
from fams import *
p=build_panel(DEV1)
def slice_panel(p,a,b):
    q=P()
    for k in ['T','O','C','F','elig','Fz','ret']: setattr(q,k,getattr(p,k)[a:b])
    q.cost=p.cost; q.n=b-a; q.N=p.N; q.end=None; return q
a0=int((ms('2022-01-01')-T0)//HMS); a1=int((ms('2023-01-01')-T0)//HMS)
full=slice_panel(p,a0,a1)
def leaky(p_,fam,q):   # control: uses the close of the bar being traded (not yet known at its open)
    S=p_.C/np.roll(p_.C,1,axis=0)-1
    return make_w_cs(p_,S,2,8,'ls','eq')
def leaky2(p_,fam,q):  # control: uses the next bar's close
    S=np.roll(p_.C,-1,axis=0)/p_.C-1
    return make_w_cs(p_,S,2,8,'ls','eq')
cfgs=[('F1',dict(avg=0,k=2,hold=24,mode='long',thr=True)),('F1',dict(avg=3,k=2,hold=8,mode='ls',thr=False)),('F2',dict(sig='abs',x=5,hold=24,side='both')),('F2',dict(sig='z',x=1.5,hold=24,side='both')),
 ('F3',dict(L=168,hold=24,k=2,mode='mom',wt='vol')),('F4',dict(L=168,hold=8,k=1,mode='mom')),('F5a',dict(L=168,k=2,hold=24)),('F5b',dict(W=168,k=2,hold=24)),('CONTROL leaky (own close)',None),('CONTROL leaky2 (next close)','2')]
rng=np.random.default_rng(5); out={}
for fam,q in cfgs:
    fn=(lambda pp:build_W(pp,fam,q)) if isinstance(q,dict) else ((lambda pp:leaky2(pp,'',None)) if q=='2' else (lambda pp:leaky(pp,'',None)))
    fams._cache.clear(); Wf=fn(full); bad=0; nz=0
    ts=rng.integers(1500,full.n-5,200)
    for t in ts:
        tr=slice_panel(full,0,int(t)+1)
        tr.C=tr.C.copy(); tr.C[-1]=np.nan; tr.ret=tr.ret.copy(); tr.ret[-1]=np.nan; tr.F=tr.F.copy(); tr.F[-1]=np.nan; tr.Fz=tr.Fz.copy(); tr.Fz[-1]=0   # only the open of bar t exists
        fams._cache.clear(); Wt=fn(tr)
        k=min(30,t)
        ok=np.allclose(Wt[-k:],Wf[t-k+1:t+1],atol=1e-12); bad+=(not ok); nz+=int((Wf[t]!=0).any())
    name=f"{fam} {q}" if isinstance(q,dict) else fam; out[name]=(bad,nz); print(name,'mismatches/200:',bad,' samples with open positions:',nz,flush=True)
json.dump(out,open(B+'leak_bp.json','w'))
