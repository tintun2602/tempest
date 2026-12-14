import numpy as np, pandas as pd, numba as nb
D='/tmp/claude-0/s/992696304241/scratchpad/research/data1m/'
SYMS='BTCUSDT ETHUSDT BNBUSDT XRPUSDT SOLUSDT DOGEUSDT ADAUSDT'.split()
T0=int(np.load(D+'BTCUSDT_t0.npy')[0])   # 2020-12-01 00:00 UTC ms
def ms(s): return int(pd.Timestamp(s,tz='UTC').value//10**6)
DEV_START=ms('2021-01-01'); DEV_END=ms('2024-07-01')      # exclusive
TEST_START=ms('2024-07-01'); TEST_END=ms('2026-12-01')
def jidx(msv): return (msv-T0)//60000

def load(sym,end_ms):
    """1m arrays truncated at end_ms (exclusive). DEV runs call this with DEV_END: TEST data never enters memory."""
    a=np.load(D+sym+'.npy',mmap_mode='r')
    n=int(jidx(end_ms)); n=(n//5)*5
    return np.ascontiguousarray(a[:,:n]).astype(np.float64)

# ---------------- indicators on 5m (all causal) ----------------
class Ind: pass
def indicators(a1):
    o1,h1,l1,c1,v1,tb1=a1
    n5=a1.shape[1]//5
    o=o1[0::5]; c=c1[4::5]
    h=h1.reshape(n5,5).max(1); l=l1.reshape(n5,5).min(1)
    v=v1.reshape(n5,5).sum(1); tb=tb1.reshape(n5,5).sum(1)
    I=Ind(); I.o,I.h,I.l,I.c,I.v,I.tb=o,h,l,c,v,tb; I.n5=n5
    pc=np.r_[np.nan,c[:-1]]
    tr=np.maximum.reduce([h-l,np.abs(h-pc),np.abs(l-pc)])
    tr[0]=h[0]-l[0]
    s=pd.Series
    I.atr=s(tr).rolling(14).mean().values
    # daily EMA200 trend, day d uses day d-1 close (288 bars/day, grid starts at UTC midnight)
    nd=n5//288
    dc=c[:nd*288].reshape(nd,288)[:,-1]
    ema=pd.Series(dc).ewm(span=200,adjust=True).mean().values
    tdir=np.where(dc>ema,1,-1).astype(float); tdir[:100]=0
    tr5=np.zeros(n5)
    for d in range(1,nd+1):
        lo=d*288; hi=min(lo+288,n5)
        if lo>=n5: break
        tr5[lo:hi]=tdir[d-1]
    I.trend=tr5
    I.cache={}
    return I

def roll(I,key,fn):
    if key not in I.cache: I.cache[key]=fn()
    return I.cache[key]

# ---------------- engine ----------------
@nb.njit(cache=True)
def engine(o,h,l,bid,ask,btp,bsl,atp,asl,ftpL,ftpS,nbars,thr,single,floating,j0,
           tr_side,tr_je,tr_xj,tr_e,tr_x,tr_t,tr_sd,tr_k,orders):
    N=o.shape[0]; K=bid.shape[0]
    nt=0
    # slot state: 0 long, 1 short
    lastk=np.full(2,-1,np.int64); pos=np.zeros(2,np.int64); je=np.zeros(2,np.int64); ep=np.zeros(2); tp=np.zeros(2); sl=np.zeros(2); kk=np.zeros(2,np.int64)
    for j in range(max(j0,6),N):
        k=(j-1)//5-1
        first=((j-1)%5==0)
        oj=o[j]; hj=h[j]; lj=l[j]
        # ---- exits
        for s in range(2):
            if pos[s]==0: continue
            sd=1.0 if s==0 else -1.0
            if j>=je[s]+nbars*5:
                tr_side[nt]=s; tr_je[nt]=je[s]; tr_xj[nt]=j; tr_e[nt]=ep[s]; tr_x[nt]=oj; tr_t[nt]=2; tr_sd[nt]=abs(ep[s]-sl[s])/ep[s]; tr_k[nt]=kk[s]; nt+=1; pos[s]=0; continue
            if s==0:
                if lj<=sl[s]:
                    if oj<sl[s]:
                        tr_x[nt]=oj; tr_t[nt]=3
                    else:
                        tr_x[nt]=sl[s]; tr_t[nt]=1
                    tr_side[nt]=s; tr_je[nt]=je[s]; tr_xj[nt]=j; tr_e[nt]=ep[s]; tr_sd[nt]=abs(ep[s]-sl[s])/ep[s]; tr_k[nt]=kk[s]; nt+=1; pos[s]=0; continue
                t=tp[s]
                if floating:
                    t=np.nan
                    if k>=0 and k*5+5>je[s]: t=ftpL[k]
                if not np.isnan(t) and hj>=t*(1+thr):
                    tr_side[nt]=s; tr_je[nt]=je[s]; tr_xj[nt]=j; tr_e[nt]=ep[s]; tr_x[nt]=t; tr_t[nt]=0; tr_sd[nt]=abs(ep[s]-sl[s])/ep[s]; tr_k[nt]=kk[s]; nt+=1; pos[s]=0
            else:
                if hj>=sl[s]:
                    if oj>sl[s]:
                        tr_x[nt]=oj; tr_t[nt]=3
                    else:
                        tr_x[nt]=sl[s]; tr_t[nt]=1
                    tr_side[nt]=s; tr_je[nt]=je[s]; tr_xj[nt]=j; tr_e[nt]=ep[s]; tr_sd[nt]=abs(ep[s]-sl[s])/ep[s]; tr_k[nt]=kk[s]; nt+=1; pos[s]=0; continue
                t=tp[s]
                if floating:
                    t=np.nan
                    if k>=0 and k*5+5>je[s]: t=ftpS[k]
                if not np.isnan(t) and lj<=t*(1-thr):
                    tr_side[nt]=s; tr_je[nt]=je[s]; tr_xj[nt]=j; tr_e[nt]=ep[s]; tr_x[nt]=t; tr_t[nt]=0; tr_sd[nt]=abs(ep[s]-sl[s])/ep[s]; tr_k[nt]=kk[s]; nt+=1; pos[s]=0
        if k<0 or k>=K: continue
        # ---- entries
        canL = pos[0]==0 and not np.isnan(bid[k]) and lastk[0]!=k
        canS = pos[1]==0 and not np.isnan(ask[k]) and lastk[1]!=k
        if single and (pos[0]!=0 or pos[1]!=0):
            canL=False; canS=False
        if first:
            if canL: orders[0]+=1
            if canS: orders[1]+=1
        fL = canL and lj<=bid[k]*(1-thr)
        fS = canS and hj>=ask[k]*(1+thr)
        if fL and fS and single:
            if abs(oj-bid[k])<=abs(ask[k]-oj): fS=False
            else: fL=False
        for s in range(2):
            if s==0 and not fL: continue
            if s==1 and not fS: continue
            if s==0:
                e=bid[k]; sv=bsl[k]; t=btp[k]
            else:
                e=ask[k]; sv=asl[k]; t=atp[k]
            if np.isnan(sv) or sv<=0: continue
            lastk[s]=k
            # entry and own stop in same bar => stopped
            hit = (lj<=sv) if s==0 else (hj>=sv)
            if hit:
                gap = (oj<sv) if s==0 else (oj>sv)
                tr_side[nt]=s; tr_je[nt]=j; tr_xj[nt]=j; tr_e[nt]=e
                if gap:
                    tr_x[nt]=oj; tr_t[nt]=3
                else:
                    tr_x[nt]=sv; tr_t[nt]=1
                tr_sd[nt]=abs(e-sv)/e; tr_k[nt]=k; nt+=1
            else:
                pos[s]=1; je[s]=j; ep[s]=e; tp[s]=t; sl[s]=sv; kk[s]=k
    return nt

def run_pair(I,a1,orders,j0,thr=1e-4):
    """orders: dict bid,ask,btp,bsl,atp,asl,ftpL,ftpS (per 5m decision), nbars, single, floating"""
    n=a1.shape[1]
    M=400000
    out=[np.zeros(M,dt) for dt in (np.int64,np.int64,np.int64,np.float64,np.float64,np.int64,np.float64,np.int64)]
    oc=np.zeros(2,np.int64)
    nan=np.full(I.n5,np.nan)
    nt=engine(a1[0],a1[1],a1[2],orders['bid'],orders['ask'],orders['btp'],orders['bsl'],orders['atp'],orders['asl'],
              orders.get('ftpL',nan),orders.get('ftpS',nan),int(orders['nbars']),thr,bool(orders['single']),bool(orders.get('floating',False)),int(j0),*out,oc)
    names=['side','je','xj','e','x','typ','sd','k']
    df=pd.DataFrame({nm:o[:nt] for nm,o in zip(names,out)})
    return df,int(oc.sum())

# ---------------- costs ----------------
def slip_t(sym,scale): return (1.0 if sym in('BTCUSDT','ETHUSDT') else 2.0)*scale
def net_bps(df,sym,fm=2.0,ft=4.0,sc=1.0):
    """net bps of entry notional. typ 0 tp(maker), 1 stop (slip 5bp), 2 time exit (slip), 3 stop gap at open (no extra slip)."""
    side=np.where(df.side.values==0,1.0,-1.0)
    e=df.e.values; x=df.x.values.copy(); typ=df.typ.values
    sl5=5e-4*sc
    x=np.where(typ==1,x*(1-side*sl5),x)
    x=np.where(typ==2,x*(1-side*slip_t(sym,sc)*1e-4),x)
    gross=side*(x/e-1)*1e4
    fee=fm+np.where(typ==0,fm,ft*sc)
    return gross-fee

# ---------------- stats ----------------
def stats(trs,start_ms,end_ms,orders_n=None,fm=2.0,ft=4.0,sc=1.0,drop_top=0.0,detail=False):
    """trs: dict sym-> trades df (with je, xj in 1m idx). Returns dict of stats."""
    frames=[]
    for s,df in trs.items():
        if len(df)==0: continue
        d=df[['je','xj','sd','side']].copy(); d['sym']=s
        d['net']=net_bps(df,s,fm,ft,sc)
        d['tm']=T0+d.xj*60000; d['te']=T0+d.je*60000
        frames.append(d)
    if not frames: return None
    d=pd.concat(frames); d=d[(d.te>=start_ms)&(d.te<end_ms)]
    if len(d)==0: return None
    if drop_top>0:
        cut=d.net.quantile(1-drop_top); d=d[d.net<=cut]
    d=d.sort_values('tm')
    nd=int((end_ms-start_ms)//86400000)
    day=((d.tm-start_ms)//86400000).astype(int).clip(0,nd-1)
    ds=np.bincount(day.values,weights=d.net.values,minlength=nd)
    r={}
    r['trades']=len(d); r['tpd']=len(d)/nd
    r['mean']=d.net.mean(); r['median']=d.net.median(); r['win']=(d.net>0).mean()*100
    w=d.net[d.net>0].sum(); lo=-d.net[d.net<0].sum(); r['pf']=w/lo if lo>0 else np.nan
    r['t']=ds.mean()/(ds.std(ddof=1)/np.sqrt(nd)) if ds.std()>0 else 0
    r['R']=(d.net/1e4/d.sd).mean()
    r['hold']=((d.tm-d.te)/60000).mean()
    r['worst_day']=ds.min(); r['worst_trade']=d.net.min()
    cs=np.cumsum(d.net.values); r['maxdd']=(np.maximum.accumulate(np.r_[0,cs])[1:]-cs).max()
    r['total']=d.net.sum()
    pp=d.groupby('sym').net.mean(); r['pairs_pos']=int((pp>0).sum()); r['n_pairs']=len(pp)
    if detail:
        r['per_pair']={k:round(v,2) for k,v in pp.items()}
        yr=pd.to_datetime(d.te,unit='ms').dt.year
        r['per_year']={int(k):round(v,2) for k,v in d.groupby(yr).net.mean().items()}
    if orders_n is not None:
        r['orders']=orders_n; r['fill']=len(d)/max(orders_n,1)*100
    return r
