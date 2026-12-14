import numpy as np, pandas as pd, numba as nb, glob, os
from load import read_zip, SYMS, C
HERE='/tmp/claude-0/s/992696304241/scratchpad/research/taker/'
MS=86400000
def ms(s): return int(pd.Timestamp(s).value//10**6)
DEV0=ms('2021-01-01'); DEV1=ms('2024-07-01')      # dev: [DEV0,DEV1)
TEST0=ms('2024-07-01'); TEST1=ms('2026-12-01')    # test: [TEST0,TEST1)
FEE=4.0
SLIP={'BTCUSDT':1.0,'ETHUSDT':1.0}
def slip(s): return SLIP.get(s,2.0)
STOPSLIP=5.0

_daily={}
def daily_close(sym):
    if sym in _daily: return _daily[sym]
    fs=sorted(glob.glob(HERE+f'd1/{sym}-1d-*.zip'))+sorted(glob.glob(C+f'*klines_{sym}_1d_{sym}-1d-*.zip'))
    d=pd.concat([read_zip(f) for f in fs]); d=d.drop_duplicates('t').sort_values('t')
    t=d.t.values.astype('int64'); t=np.where(t>1e14,t//1000,t)
    s=pd.Series(d.c.values,index=(t//MS))
    _daily[sym]=s; return s

def load5(sym,end,start=0):
    df=pd.read_pickle(HERE+f'{sym}_5m.pkl')
    df=df[(df.t<end)&(df.t>=start)].reset_index(drop=True)
    return df

class D: pass
def feats(sym,end,vol_n=288,start=0):
    df=load5(sym,end,start); d=D(); d.sym=sym
    for k in ['t','o','h','l','c','v','tbv','n','qv']:
        setattr(d,k,df[k if k!='tbv' else 'tbv'].values.astype('float64') if k!='t' else df.t.values.astype('int64'))
    c=d.c; n=len(c)
    d.n=n
    ret=np.empty(n); ret[0]=0; ret[1:]=c[1:]/c[:-1]-1; d.ret=ret
    sr=pd.Series(ret)
    d.sigma=sr.rolling(vol_n).std().shift(1).values        # past-only
    d.vmean=pd.Series(d.v).rolling(vol_n).mean().shift(1).values
    d.vr=d.v/d.vmean
    d.tsell=1-d.tbv/np.where(d.v>0,d.v,np.nan)
    pc=np.r_[c[0],c[:-1]]
    tr=np.maximum(d.h-d.l,np.maximum(abs(d.h-pc),abs(d.l-pc)))
    d.atr=pd.Series(tr).rolling(14).mean().values       # includes bar i (closed)
    d.rng=(d.h-d.l)/c*1e4
    # daily EMA200 trend, previous completed days only
    dc=daily_close(sym); dc=dc[dc.index< (d.t[-1]//MS)]  # drop incomplete tail day for safety
    ema=dc.ewm(span=200,adjust=False,min_periods=100).mean()
    day=d.t//MS
    prev=ema.reindex(day-1).values; prevc=dc.reindex(day-1).values
    d.dema=prev
    d.trend=np.where(np.isnan(prev),0,np.sign(c-prev)).astype('int8')   # +1 above daily EMA200 of prior completed days
    d.ema36=pd.Series(c).ewm(span=36,adjust=False).mean().values
    d.valid=(d.t>=max(DEV0,start))
    return d

@nb.njit(cache=True)
def sim(o,h,l,c,sig,stop,cond,atr,epx,maxb,tgtk,trailk):
    n=len(o); mx=n//2+10
    ti=np.empty(mx,np.int64); tx=np.empty(mx,np.int64); td=np.empty(mx,np.int8)
    tg=np.empty(mx); ts=np.empty(mx,np.int8); tr=np.empty(mx)
    k=0; i=0
    while i<n-2:
        d=sig[i]
        if d==0:
            i+=1; continue
        e=i+1
        ep=epx[e] if epx[e]>0 else o[e]
        st=stop[i]; hasst=st==st
        if hasst:
            if d*(ep-st)<=0:
                i+=1; continue
        risk=np.nan
        tgt=np.nan
        if hasst:
            risk=abs(ep-st)/ep*1e4
            if tgtk>0: tgt=ep+d*tgtk*abs(ep-st)
        ext=ep
        j=e; exitp=np.nan; flag=0; xi=-1
        while True:
            if hasst:
                if d==1:
                    if o[j]<=st:
                        exitp=o[j]; flag=1
                    elif l[j]<=st:
                        exitp=st; flag=1
                else:
                    if o[j]>=st:
                        exitp=o[j]; flag=1
                    elif h[j]>=st:
                        exitp=st; flag=1
            if flag==1:
                xi=j; break
            if tgt==tgt:
                if d==1 and h[j]>=tgt:
                    exitp=max(tgt,o[j]); xi=j; flag=2; break
                if d==-1 and l[j]<=tgt:
                    exitp=min(tgt,o[j]); xi=j; flag=2; break
            # close-of-bar decisions: exit at next open
            if j-e+1>=maxb or j>=n-2:
                exitp=o[j+1]; xi=j+1; flag=0; break
            cd=cond[j]
            if (d==1 and (cd&1)!=0) or (d==-1 and (cd&2)!=0):
                exitp=o[j+1]; xi=j+1; flag=0; break
            if trailk>0 and hasst:
                if d==1:
                    if c[j]>ext: ext=c[j]
                    ns=ext-trailk*atr[j]
                    if ns>st: st=ns
                else:
                    if c[j]<ext: ext=c[j]
                    ns=ext+trailk*atr[j]
                    if ns<st: st=ns
            j+=1
        ti[k]=i; tx[k]=xi; td[k]=d; tg[k]=d*(exitp/ep-1)*1e4; ts[k]=flag; tr[k]=risk
        k+=1
        i=xi if flag!=0 else xi  # stop/target exit in bar xi: next signal bar xi; open-exits at xi: signal from xi
    return ti[:k],tx[:k],td[:k],tg[:k],ts[:k],tr[:k]

class T: pass
def run_sym(d,sig,stop,cond=None,maxb=10**6,tgtk=0.0,trailk=0.0,epx=None,mask=None):
    n=d.n
    sg=sig.astype(np.int8).copy()
    if mask is not None: sg[~mask]=0
    sg[~d.valid]=0
    if cond is None: cond=np.zeros(n,np.int8)
    if epx is None: epx=np.zeros(n)
    st=np.full(n,np.nan) if stop is None else stop
    ti,tx,td,tg,ts,tr=sim(d.o,d.h,d.l,d.c,sg,st,cond,d.atr,epx,maxb,tgtk,trailk)
    r=T(); r.sym=d.sym; r.ti=ti; r.tx=tx; r.td=td; r.g=tg; r.fl=ts; r.risk=tr
    r.t=d.t[ti+1]; r.tex=d.t[np.minimum(tx,n-1)]
    return r

def net(r,mult=1.0,fee=FEE):
    s=slip(r.sym)
    xs=np.where(r.fl==1,STOPSLIP,s)
    return r.g-mult*(2*fee+s+xs)

def cat(rs):
    """rs list of T -> arrays"""
    o=T()
    o.sym=np.concatenate([np.full(len(r.t),SYMS.index(r.sym)) for r in rs]) if rs else np.zeros(0,int)
    for a in ['t','tex','g','fl','risk','ti','tx','td']:
        setattr(o,a,np.concatenate([getattr(r,a) for r in rs]))
    o.rs=rs
    return o

def netall(rs,mult=1.0,fee=FEE):
    return np.concatenate([net(r,mult,fee) for r in rs])

def stats(rs,t0,t1,mult=1.0,fee=FEE,full=False):
    """rs: list of T (one per symbol); trades restricted to entry time in [t0,t1)"""
    nets=[];ts=[];sy=[];hold=[];riskb=[];tex=[]
    for r in rs:
        m=(r.t>=t0)&(r.t<t1)
        nn=net(r,mult,fee)[m]
        nets.append(nn); ts.append(r.t[m]); sy.append(np.full(m.sum(),SYMS.index(r.sym)))
        hold.append((r.tx-r.ti-1)[m]); riskb.append(r.risk[m])
    x=np.concatenate(nets); t=np.concatenate(ts); sy=np.concatenate(sy); hold=np.concatenate(hold); rk=np.concatenate(riskb)
    nd=int((t1-t0)//MS)
    out={'n':len(x)}
    if len(x)==0:
        out.update(dict(per_day=0,mean=np.nan,med=np.nan,win=np.nan,pf=np.nan,t=np.nan,pairs_pos=0,years_pos=0,hold=np.nan,worst_day=np.nan,mdd=np.nan,R=np.nan,sum=0,gross=np.nan,stopfrac=np.nan))
        return out
    day=((t-t0)//MS).astype(int)
    ds=np.bincount(day,weights=x,minlength=nd)[:nd]
    sd=ds.std(ddof=1)
    out['per_day']=len(x)/nd
    out['mean']=x.mean(); out['med']=np.median(x); out['win']=(x>0).mean()*100
    gp=x[x>0].sum(); gl=-x[x<0].sum(); out['pf']=gp/gl if gl>0 else np.inf
    out['t']=ds.mean()/(sd/np.sqrt(nd)) if sd>0 else np.nan
    pm=[x[sy==k].mean() if (sy==k).any() else np.nan for k in range(7)]
    out['pair_means']=pm
    out['pairs_pos']=int(sum(1 for v in pm if v==v and v>0))
    yr=pd.to_datetime(t,unit='ms').year.values
    ym={int(y):float(x[yr==y].mean()) for y in np.unique(yr)}
    out['year_means']=ym
    out['years_pos']=int(all(v>0 for v in ym.values()))
    out['hold']=hold.mean()
    out['worst_day']=ds.min(); cs=np.cumsum(ds); out['mdd']=float((np.maximum.accumulate(cs)-cs).max())
    ok=~np.isnan(rk)
    out['R']=float((x[ok]/rk[ok]).mean()) if ok.any() else np.nan
    out['sum']=x.sum()
    out['gross']=float(np.concatenate([r.g[(r.t>=t0)&(r.t<t1)] for r in rs]).mean())
    out['stopfrac']=float(np.concatenate([(r.fl[(r.t>=t0)&(r.t<t1)]==1) for r in rs]).mean())
    return out
