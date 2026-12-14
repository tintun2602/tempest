import numpy as np, pandas as pd
from numba import njit
E0=54.0; GOAL=1000.0; RUIN=12.0
# same method as swing2/run5.py (simpath/boot copied, extended with two optional per-trade rules)
@njit(cache=True)
def simpath(ent,ext,R,mq,sp,f,maxopen,tend,stopgoal,capm):
    E=E0; nopen=0
    pxt=np.zeros(16); pv=np.zeros(16)
    status=0; skipped=0
    for q in range(len(ent)+1):
        lim = ent[q] if q<len(ent) else tend
        while nopen>0:
            j=0
            for u in range(1,nopen):
                if pxt[u]<pxt[j]: j=u
            if pxt[j]>lim: break
            E=max(E+pv[j],0.0)
            pxt[j]=pxt[nopen-1]; pv[j]=pv[nopen-1]; nopen-=1
            if E<RUIN: status=2; return E,status,skipped
            if stopgoal and E>=GOAL: status=1; return E,status,skipped
        if q==len(ent): break
        if ent[q]>=tend: break
        if nopen>=maxopen: continue
        if mq[q]>0 and f*E<mq[q]:
            skipped+=1; continue
        fe=f
        if capm>0: fe=min(f,capm*sp[q])
        pxt[nopen]=ext[q]; pv[nopen]=fe*E*R[q]; nopen+=1
    return E,status,skipped

@njit(cache=True)
def boot(blk_ptr,eoff,dur,R,rk,mq,sp,draws,H,SLOT,f,maxopen,stopgoal,capm):
    P=draws.shape[0]; outE=np.zeros(P); outS=np.zeros(P,np.int64); outK=np.zeros(P)
    tend=H*SLOT
    for p in range(P):
        cnt=0
        for h in range(H):
            b=draws[p,h]; cnt+=blk_ptr[b+1]-blk_ptr[b]
        ent=np.zeros(cnt); ext=np.zeros(cnt); r=np.zeros(cnt); key=np.zeros(cnt,np.int64); m=np.zeros(cnt); s=np.zeros(cnt)
        c=0
        for h in range(H):
            b=draws[p,h]
            for u in range(blk_ptr[b],blk_ptr[b+1]):
                ent[c]=h*SLOT+eoff[u]; ext[c]=ent[c]+dur[u]; r[c]=R[u]; m[c]=mq[u]; s[c]=sp[u]; key[c]=np.int64(ent[c])*16+rk[u]; c+=1
        o=np.argsort(key)
        E,st,sk=simpath(ent[o],ext[o],r[o],m[o],s[o],f,maxopen,tend,stopgoal,capm)
        outE[p]=E; outS[p]=st; outK[p]=sk
    return outE,outS,outK

def prep(t,var,univ,S4,btc_min=0.0):
    d=t[t['var']==var]
    if univ==4: d=d[d.symbol.isin(S4)]
    d=d.assign(en=d.entry_time_ms.astype('int64'),ex=d.exit_time_ms.astype('int64'))
    d['dist']=d.stop_pct*d.entry_price
    d['mq']=np.where(d.symbol=='BTCUSDT',btc_min*d.dist,0.0)
    return d.sort_values(['en','rk']).reset_index(drop=True)

def summ(E,S):
    return dict(Pgoal=(S==1).mean(),Pruin=(S==2).mean(),med=np.median(E),p25=np.percentile(E,25),p75=np.percentile(E,75))

def blocks(d,months):
    mk=pd.to_datetime(d.en,unit='ms').dt.to_period('M')
    ptr=[0]; eo=[];du=[];RR=[];rk=[];mq=[];sp=[]
    for mth in months:
        g=d[mk==mth]; ms=mth.start_time.value//10**6
        eo+=list(g.en-ms); du+=list(g.ex-g.en); RR+=list(g.R); rk+=list(g.rk); mq+=list(g.mq); sp+=list(g.stop_pct); ptr.append(ptr[-1]+len(g))
    return (np.array(ptr,np.int64),np.array(eo,float),np.array(du,float),np.array(RR,float),np.array(rk,np.int64),np.array(mq,float),np.array(sp,float))
