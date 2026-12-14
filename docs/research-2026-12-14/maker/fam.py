import numpy as np, pandas as pd
from lib import roll
nan=np.nan
def _blank(n):
    return {k:np.full(n,nan) for k in ('bid','ask','btp','bsl','atp','asl','ftpL','ftpS')}
def _finish(O,I,nbars,single=True,floating=False):
    # post-only sanity: bid <= close, ask >= close
    c=I.c; okk=I.atr>0
    O['bid']=np.where(okk,O['bid'],nan); O['ask']=np.where(okk,O['ask'],nan)
    O['bid']=np.where(O['bid']<=c,O['bid'],nan); O['ask']=np.where(O['ask']>=c,O['ask'],nan)
    O['nbars']=nbars; O['single']=single; O['floating']=floating
    return O
def _spread(O,key,k,L):
    """persist an order set decided at k for L bars (newest wins): shift arrays by i."""
    pass

# ---------- family 1: wick catcher ----------
def wick(I,a,b,c,N,mode):
    n=I.n5; O=_blank(n); atr=I.atr; cl=I.c
    bid=cl-a*atr; ask=cl+a*atr
    tr=I.trend
    if mode=='both': okb=np.ones(n,bool); oks=np.ones(n,bool)
    elif mode=='with': okb=tr>0; oks=tr<0
    elif mode=='against': okb=tr<0; oks=tr>0
    O['bid']=np.where(okb,bid,nan); O['ask']=np.where(oks,ask,nan)
    O['btp']=bid+b*atr; O['bsl']=bid-c*atr; O['atp']=ask-b*atr; O['asl']=ask+c*atr
    return _finish(O,I,N)

# ---------- family 2: bands ----------
def bands(I,W,mtype,k,s,N,quiet):
    n=I.n5; O=_blank(n); cl=I.c
    if mtype=='ema': m=roll(I,('ema',W),lambda:pd.Series(cl).ewm(span=W,adjust=False).mean().values)
    else:
        tp_=(I.h+I.l+I.c)/3
        m=roll(I,('vw',W),lambda:(pd.Series(tp_*I.v).rolling(W).sum()/pd.Series(I.v).rolling(W).sum()).values)
    sd=roll(I,('sd',W),lambda:pd.Series(cl).rolling(W).std().values)
    if quiet:
        def er():
            ch=np.abs(pd.Series(cl).diff(48).values); pa=pd.Series(np.abs(np.diff(cl,prepend=cl[0]))).rolling(48).sum().values
            return ch/pa
        ok=roll(I,'er',er)<0.25
    else: ok=np.ones(n,bool)
    bid=m-k*sd; ask=m+k*sd
    O['bid']=np.where(ok,bid,nan); O['ask']=np.where(ok,ask,nan)
    O['btp']=m.copy(); O['atp']=m.copy()
    O['bsl']=m-(k+s)*sd; O['asl']=m+(k+s)*sd
    return _finish(O,I,N)

def _persist(arrs,trig,L):
    """arrs: dict name->array (values valid where trig). Copy each trigger's values forward L bars; newest wins."""
    n=len(trig); out={nm:np.full(n,nan) for nm in arrs}
    for i in range(L):
        idx=np.where(trig)[0]; idx=idx[idx+i<n]
        for nm,a in arrs.items():
            tgt=idx+i
            free=np.isnan(out[nm][tgt]) if nm in ('bid','ask') else None
            ok=np.isnan(out['bid'][tgt]) if nm.startswith('b') else np.isnan(out['ask'][tgt])
        # simple approach below
    return out

def persist_orders(O,L):
    """O has per-decision orders; keep each order alive for L decisions unless replaced by a newer one (side by side)."""
    n=len(O['bid'])
    for side,keys in (('b',('bid','btp','bsl')),('a',('ask','atp','asl'))):
        base={kk:O[kk].copy() for kk in keys}
        trig=~np.isnan(base[keys[0]])
        res={kk:np.full(n,nan) for kk in keys}
        for i in range(L):
            idx=np.where(trig)[0]; idx=idx[idx+i<n]
            tgt=idx+i
            free=np.isnan(res[keys[0]][tgt])
            for kk in keys: res[kk][tgt[free]]=base[kk][idx[free]]
        for kk in keys: O[kk]=res[kk]
    return O

# ---------- family 3: flush bids / squeeze asks ----------
def flush(I,m,q,d,K,b,c,N):
    n=I.n5; O=_blank(n); atr=I.atr
    vmed=roll(I,'vmed',lambda:pd.Series(I.v).rolling(288).median().shift(1).values)
    body=I.o-I.c
    down=(body>=m*atr)&(I.v>=q*vmed)
    up=((-body)>=m*atr)&(I.v>=q*vmed)
    bid=I.l-d*atr; ask=I.h+d*atr
    O['bid']=np.where(down,bid,nan); O['ask']=np.where(up,ask,nan)
    O['btp']=O['bid']+b*atr; O['bsl']=O['bid']-c*atr; O['atp']=O['ask']-b*atr; O['asl']=O['ask']+c*atr
    O=persist_orders(O,K)
    return _finish(O,I,N)

# ---------- family 4: passive entry for directional signals ----------
def passive(I,sig,par,p,K,b,N,c=2.0):
    n=I.n5; O=_blank(n); atr=I.atr; cl=I.c
    if sig=='brk':
        L=par
        hi=roll(I,('hi',L),lambda:pd.Series(I.h).rolling(L).max().shift(1).values)
        lo=roll(I,('lo',L),lambda:pd.Series(I.l).rolling(L).min().shift(1).values)
        up=cl>hi; dn=cl<lo
    else:
        z=(cl-np.r_[np.full(12,nan),cl[:-12]])/(atr*np.sqrt(12))
        up=z>=par; dn=z<=-par
    bid=cl-p*atr; ask=cl+p*atr
    O['bid']=np.where(up,bid,nan); O['ask']=np.where(dn,ask,nan)
    O['btp']=O['bid']+b*atr; O['bsl']=O['bid']-c*atr; O['atp']=O['ask']-b*atr; O['asl']=O['ask']+c*atr
    O=persist_orders(O,K)
    return _finish(O,I,N)

# ---------- family 5: symmetric grid / MM ----------
def grid(I,a,e,c,N):
    n=I.n5; O=_blank(n); atr=I.atr; cl=I.c
    O['bid']=cl-a*atr; O['ask']=cl+a*atr
    O['bsl']=O['bid']-c*atr; O['asl']=O['ask']+c*atr
    O['btp']=np.full(n,nan); O['atp']=np.full(n,nan)
    O['ftpL']=cl+e*atr; O['ftpS']=cl-e*atr
    return _finish(O,I,N,single=False,floating=True)

# ---------- family 6: own ideas ----------
def imbalance(I,x,d,K,b,N,c=2.0):
    """taker-flow imbalance fade: aggressive sellers dominated bar -> bid below close"""
    n=I.n5; O=_blank(n); atr=I.atr; cl=I.c
    imb=2*I.tb/np.maximum(I.v,1e-12)-1
    vmed=roll(I,'vmed',lambda:pd.Series(I.v).rolling(288).median().shift(1).values)
    big=I.v>=vmed
    dn=(imb<=-x)&big; up=(imb>=x)&big
    O['bid']=np.where(dn,cl-d*atr,nan); O['ask']=np.where(up,cl+d*atr,nan)
    O['btp']=O['bid']+b*atr; O['bsl']=O['bid']-c*atr; O['atp']=O['ask']-b*atr; O['asl']=O['ask']+c*atr
    O=persist_orders(O,K)
    return _finish(O,I,N)

def lead(I,Ib,x,d,K,b,N,c=2.0):
    """BTC-led catch-up: BTC bar moved >= x ATR_btc, this pair moved less than half as much (in own ATR) -> passive entry in BTC's direction."""
    n=I.n5; O=_blank(n); atr=I.atr; cl=I.c
    rb=(Ib.c-Ib.o)/Ib.atr; rs=(I.c-I.o)/atr
    up=(rb>=x)&(rs<0.5*rb); dn=(rb<=-x)&(rs>0.5*rb)
    O['bid']=np.where(up,cl-d*atr,nan); O['ask']=np.where(dn,cl+d*atr,nan)
    O['btp']=O['bid']+b*atr; O['bsl']=O['bid']-c*atr; O['atp']=O['ask']-b*atr; O['asl']=O['ask']+c*atr
    O=persist_orders(O,K)
    return _finish(O,I,N)
