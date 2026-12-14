import sys, itertools, json, pickle, time
sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
import numpy as np, pandas as pd
import eng
from eng import *

def rmin(a,n):  # rolling min of prior n bars (excl current)
    return pd.Series(a).rolling(n).min().shift(1).values
def rmax(a,n):
    return pd.Series(a).rolling(n).max().shift(1).values
def i8(a): return a.astype(np.int8)

# ---------------- signal functions: (d,p,ctx) -> sig(int8 array), stop(array)
def sig_flush(d,p,ctx=None):
    z=d.ret/d.sigma
    rg=d.atr/d.c*1e4>=p['rg']
    base=(d.vr>=p['m'])&rg
    lg=(z<=-p['k'])&base; sh=(z>=p['k'])&base
    if p['ts']>0:
        lg&=d.tsell>=p['ts']; sh&=(1-d.tsell)>=p['ts']
    sig=i8(lg*1-sh*1)
    stop=np.where(sig==1,d.l,np.where(sig==-1,d.h,np.nan))
    return sig,stop
def sig_fail(d,p,ctx=None):
    N=p['N']; lo=rmin(d.l,N); hi=rmax(d.h,N)
    lg=(d.l<lo)&(d.c>lo); sh=(d.h>hi)&(d.c<hi)
    if p['mr']>0:
        lg&=(d.c-d.l)/d.c*1e4>=p['mr']; sh&=(d.h-d.c)/d.c*1e4>=p['mr']
    sig=i8(lg*1-sh*1)
    stop=np.where(sig==1,d.l,np.where(sig==-1,d.h,np.nan))
    return sig,stop
def sig_impulse(d,p,ctx=None):
    z=d.ret/d.sigma; rg=d.atr/d.c*1e4>=p['rg']
    rngp=np.where(d.h>d.l,d.h-d.l,np.nan)
    loc=(d.c-d.l)/rngp
    base=(d.vr>=p['m'])&rg
    lg=(z>=p['k'])&base&(loc>=0.8); sh=(z<=-p['k'])&base&(loc<=0.2)
    sig=i8(lg*1-sh*1)
    stop=np.where(sig==1,d.c-2*d.atr,np.where(sig==-1,d.c+2*d.atr,np.nan))
    return sig,stop
def align(d,ref,arr):
    return pd.Series(arr,index=ref.t).reindex(d.t).values
def sig_leadlag(d,p,ctx):
    b=ctx['BTC']
    if d.sym=='BTCUSDT': return np.zeros(d.n,np.int8),np.full(d.n,np.nan)
    bret=align(d,b,b.ret); bsig=align(d,b,b.sigma)
    a=pd.Series(d.ret); bb=pd.Series(bret)
    W=2016
    beta=(a*bb).rolling(W).mean().shift(1)-a.rolling(W).mean().shift(1)*bb.rolling(W).mean().shift(1)
    beta=(beta/bb.rolling(W).var(ddof=0).shift(1)).values
    res=d.ret-beta*bret
    rs=pd.Series(res).rolling(288).std().shift(1).values
    zb=bret/bsig; zr=res/rs
    lg=(zb>=p['k'])&(zr<=-p['z0']); sh=(zb<=-p['k'])&(zr>=p['z0'])
    sig=i8(lg*1-sh*1)
    return sig,np.where(sig==1,d.c-3*d.atr,np.where(sig==-1,d.c+3*d.atr,np.nan))
def imb(d,n):
    return pd.Series(2*d.tbv-d.v).rolling(n).sum().values/pd.Series(d.v).rolling(n).sum().values
def sig_flow(d,p,ctx=None):
    n=p['n']; I=pd.Series(imb(d,n))
    z=((I-I.rolling(2016).mean().shift(1))/I.rolling(2016).std().shift(1)).values
    rn=pd.Series(d.c).pct_change(n).values
    if p['mode']=='mom': lg=z>=p['z']; sh=z<=-p['z']
    elif p['mode']=='rev': lg=z<=-p['z']; sh=z>=p['z']
    else:  # absorption: heavy taker selling but price not down -> long
        lg=(z<=-p['z'])&(rn>=0); sh=(z>=p['z'])&(rn<=0)
    sig=i8(lg*1-sh*1)
    return sig,np.where(sig==1,d.c-3*d.atr,np.where(sig==-1,d.c+3*d.atr,np.nan))
def sig_chan(d,p,ctx=None):
    N=p['N']; hi=rmax(d.h,N); lo=rmin(d.l,N)
    rg=d.atr/d.c*1e4>=p['rg']
    lg=(d.c>hi)&rg; sh=(d.c<lo)&rg
    sig=i8(lg*1-sh*1); tk=p['tr']
    return sig,np.where(sig==1,d.c-tk*d.atr,np.where(sig==-1,d.c+tk*d.atr,np.nan))
def sig_pdsweep(d,p,ctx=None):
    day=d.t//MS
    g=pd.DataFrame({'day':day,'h':d.h,'l':d.l})
    dd=g.groupby('day').agg(h=('h','max'),l=('l','min'))
    pdh=dd.h.shift(1).reindex(day).values; pdl=dd.l.shift(1).reindex(day).values
    lg=(d.l<pdl)&(d.c>pdl); sh=(d.h>pdh)&(d.c<pdh)
    if p['mr']>0:
        lg&=(d.c-d.l)/d.c*1e4>=p['mr']; sh&=(d.h-d.c)/d.c*1e4>=p['mr']
    sig=i8(lg*1-sh*1)
    return sig,np.where(sig==1,d.l,np.where(sig==-1,d.h,np.nan))
def sig_compress(d,p,ctx=None):
    M=p['M']; rg=d.h-d.l
    prev=np.r_[np.nan,rg[:-1]]
    narrow=prev<=pd.Series(rg).rolling(M).min().shift(2).values   # bar i-1 narrowest of the M bars before it
    ph=np.r_[np.nan,d.h[:-1]]; pl=np.r_[np.nan,d.l[:-1]]
    big=d.vr>=1.5
    lg=narrow&(d.c>ph)&big; sh=narrow&(d.c<pl)&big
    sig=i8(lg*1-sh*1)
    return sig,np.where(sig==1,d.c-1.5*d.atr,np.where(sig==-1,d.c+1.5*d.atr,np.nan))

SIGFN={'flush':sig_flush,'fail':sig_fail,'impulse':sig_impulse,'leadlag':sig_leadlag,'flow':sig_flow,
       'chan':sig_chan,'pdsweep':sig_pdsweep,'compress':sig_compress}

# exits: dict(xt=..., xp=...) -> kwargs for run_sym
def exit_kw(d,x):
    t=x['xt']; v=x['xp']
    if t=='time': return dict(maxb=int(v))
    if t=='tgt': return dict(maxb=x.get('mb',36),tgtk=float(v))
    if t=='ema':
        cond=((d.c>=d.ema36)*1+(d.c<=d.ema36)*2).astype(np.int8)
        return dict(maxb=int(v),cond=cond)
    if t=='trail': return dict(maxb=x.get('mb',288),trailk=float(v))
    raise ValueError(t)

def apply_view(d,sig,view):
    if view=='all': return sig
    if view=='with': return np.where(d.trend==sig,sig,0).astype(np.int8)
    if view=='against': return np.where(d.trend==-sig,sig,0).astype(np.int8)

def grid(**kw):
    ks=list(kw); return [dict(zip(ks,v)) for v in itertools.product(*[kw[k] for k in ks])]

def run_family(name,sigkind,sgrid,xgrid,views,feats_,t0,t1,ctx=None,epx_fn=None,cache_sig=None):
    rows=[]
    for sp in sgrid:
        sg={s.sym:SIGFN[sigkind](s,sp,ctx) for s in feats_}
        for x in xgrid:
            for v in views:
                rs=[]
                for s in feats_:
                    sig,stop=sg[s.sym]
                    sig=apply_view(s,sig,v)
                    rs.append(run_sym(s,sig,stop,**exit_kw(s,x)))
                st=stats(rs,t0,t1)
                row=dict(fam=name,view=v,**{f's_{k}':val for k,val in sp.items()},**{k:val for k,val in x.items()})
                row.update({k:val for k,val in st.items() if k not in('pair_means','year_means')})
                row['pair_means']=st.get('pair_means'); row['year_means']=st.get('year_means')
                row['st5']=stats(rs,t0,t1,fee=5.0)['mean'] if st['n']>0 else np.nan
                rows.append(row)
    return pd.DataFrame(rows)

def load_all(end,vol_n=288):
    return [feats(s,end) for s in SYMS]
