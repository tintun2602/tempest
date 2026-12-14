import sys, glob, io, zipfile, json, time, itertools
sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
import numpy as np, pandas as pd, numba as nb
from load import read_zip
B='/tmp/claude-0/s/992696304241/scratchpad/research/broad/'
HMS=3600000; DMS=86400000
def ms(s): return int(pd.Timestamp(s).value//10**6)
DEV0=ms('2021-01-01'); DEV1=ms('2024-07-01'); TEST0=ms('2024-07-01'); TEST1=ms('2026-12-01'); T0=ms('2020-12-01')
LIST=json.load(open(B+'listing.json'))
COINS=[c.replace('USDC','USDT') for c in open(B+'usdc_all.txt').read().split() if c!='MATICUSDC' and LIST[c]['usdc'][-1]=='2026-11']
FEE=4.0
def slip_of(sym):
    if sym in('BTCUSDT','ETHUSDT'): return 1.0
    if sym in('BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT'): return 3.0
    return 6.0
def first_full(sym):
    m0=LIST[sym.replace('USDT','USDC')]['twin'][0]
    if m0<'2020-12': return T0
    y,m=map(int,m0.split('-')); m+=1
    if m==13: y+=1; m=1
    return ms(f'{y}-{m:02d}-01')

class P: pass
def build_panel(end):
    """hourly panel truncated at end (exclusive)."""
    T=np.arange(T0,end,HMS); n=len(T); N=len(COINS)
    O=np.full((n,N),np.nan); C=np.full((n,N),np.nan); F=np.full((n,N),np.nan)
    for i,s in enumerate(COINS):
        fs=sorted(glob.glob(B+f'k1h/{s}-*.zip'))
        if not fs: continue
        d=pd.concat([read_zip(f) for f in fs]); t=d.t.values.astype('int64'); t=np.where(t>1e14,t//1000,t)
        d=d.assign(t=t).drop_duplicates('t'); d=d[(d.t>=T0)&(d.t<end)]
        ix=((d.t.values-T0)//HMS).astype(int); O[ix,i]=d.o.values; C[ix,i]=d.c.values
        ff=sorted(glob.glob(B+f'fr/{s}-*.zip')); rows=[]
        for f in ff:
            z=zipfile.ZipFile(f); x=pd.read_csv(io.BytesIO(z.read(z.namelist()[0])),header=None)
            x=x[pd.to_numeric(x.iloc[:,0],errors='coerce').notna()]
            rows.append(pd.DataFrame({'t':x.iloc[:,0].astype('int64').values,'r':x.iloc[:,2].astype(float).values}))
        fr=pd.concat(rows).drop_duplicates('t'); fr=fr[(fr.t>=T0)&(fr.t<end)]
        ix=((fr.t.values-T0)//HMS).astype(int)
        # two events in one hour would overwrite; sum them
        col=np.zeros(n); cnt=np.zeros(n); np.add.at(col,ix,fr.r.values); np.add.at(cnt,ix,1)
        F[:,i]=np.where(cnt>0,col,np.nan)
    p=P(); p.T=T; p.O=O; p.C=C; p.F=F; p.end=end; p.n=n; p.N=N
    ff_=np.array([first_full(s) for s in COINS]); p.elig=(T[:,None]>=ff_[None,:])&np.isfinite(O)
    p.cost=np.array([(FEE+slip_of(s))/1e4 for s in COINS])
    p.cost5=np.array([(5.0+slip_of(s))/1e4 for s in COINS])
    p.Fz=np.nan_to_num(F)
    r=np.full((n,N),np.nan); r[1:]=C[1:]/C[:-1]-1; p.ret=r
    return p

def lag(a,k):
    out=np.full_like(a,np.nan)
    if k>0: out[k:]=a[:-k]
    else: out=a.copy()
    return out
def roll_sum(a,w):
    z=np.nan_to_num(a); cs=np.cumsum(z,axis=0); out=cs.copy(); out[w:]=cs[w:]-cs[:-w]
    cn=np.cumsum(np.isfinite(a),axis=0).astype(float); cc=cn.copy(); cc[w:]=cn[w:]-cn[:-w]
    return out,cc
# ---------- score matrices: row t usable for a trade at open of bar t (information up to close of bar t-1)
def sc_fund(p,days):
    """mean of funding events with timestamp < T_t over the last `days` days; days=0 -> last settled event"""
    F=p.F
    if days==0:
        ff=pd.DataFrame(F).ffill().values      # last event at or before row
        return lag(ff,1)                       # events strictly before T_t
    s,c=roll_sum(F,days*24); m=np.where(c>0,s/np.maximum(c,1),np.nan)
    return lag(m,1)
def sc_ret(p,L,skip=1):
    C=p.C; out=np.full_like(C,np.nan)
    # score_t = C[t-1-skip]/C[t-1-skip-L]-1
    num=lag(C,1+skip); den=lag(C,1+skip+L)
    return num/den-1
def sc_resid(p,L,W=720):
    btc=COINS.index('BTCUSDT'); r=p.ret; rb=r[:,btc:btc+1]
    # rolling beta (past W hourly returns, shifted 1)
    def rm(a):
        s,c=roll_sum(a,W); return s/np.maximum(c,1)
    m_r=rm(r); m_b=rm(np.where(np.isfinite(r),rb,np.nan)); m_rb=rm(r*rb); m_bb=rm(np.where(np.isfinite(r),rb*rb,np.nan))
    beta=lag((m_rb-m_r*m_b)/np.maximum(m_bb-m_b**2,1e-12),1)
    num=lag(p.C,2); den=lag(p.C,2+L); R=num/den-1
    bn=lag(p.C[:,btc:btc+1],2)/lag(p.C[:,btc:btc+1],2+L)-1
    return R-beta*bn
def vol_mat(p,W=168):
    r=p.ret; s,c=roll_sum(r,W); s2,_=roll_sum(r*r,W); m=s/np.maximum(c,1); v=np.sqrt(np.maximum(s2/np.maximum(c,1)-m*m,1e-12))
    v[c<W//2]=np.nan
    return lag(v,1)

# ---------- cross-sectional weights
def make_w_cs(p,S,k,hold,mode='ls',wt='eq',thr=None,phase=0,V=None,minn=8):
    n,N=S.shape; W=np.zeros((n,N)); cur=np.zeros(N)
    elig=p.elig; O=p.O
    for t in range(0,n):
        if (t-phase)%hold==0:
            valid=elig[t]&np.isfinite(S[t])
            if wt=='vol': valid&=np.isfinite(V[t])
            cur=np.zeros(N)
            idx=np.flatnonzero(valid)
            if len(idx)>=max(minn,2*k):
                sv=S[t,idx]; o=np.argsort(sv); lo=idx[o[:k]]; hi=idx[o[-k:]]
                ok=True
                if thr is not None:
                    spread=S[t,hi].mean()-S[t,lo].mean()
                    ok=spread>thr
                if ok:
                    lg=0.5 if mode=='ls' else 1.0
                    if mode in('ls','long'):
                        w=np.ones(k) if wt=='eq' else 1/V[t,hi]
                        cur[hi]=lg*w/w.sum()
                    if mode in('ls','short'):
                        w=np.ones(k) if wt=='eq' else 1/V[t,lo]
                        cur[lo]=-lg*w/w.sum()
        W[t]=cur
    return W

@nb.njit(cache=True)
def _ts_w(sig,elig,hold,n,N,wgt):
    W=np.zeros((n,N))
    for i in range(N):
        until=-1; d=0.0
        for t in range(n):
            if t<until:
                W[t,i]=d*wgt; continue
            if elig[t,i] and sig[t,i]!=0:
                until=t+hold; d=sig[t,i]; W[t,i]=d*wgt
    return W
def make_w_ts(p,sig,hold,slots=6):
    return _ts_w(sig.astype(np.int8),p.elig,hold,p.n,p.N,1.0/slots)

# ---------- evaluation
def evaluate(p,W,t0,t1,cost=None):
    cost=p.cost if cost is None else cost
    n=p.n; N=p.N; O=p.O
    nxt=np.full((n,N),np.nan); nxt[:-1]=O[1:]/O[:-1]-1
    pr=np.nansum(W*nxt,axis=1)
    Wp=np.vstack([np.zeros((1,N)),W[:-1]])
    dW=np.abs(W-Wp); cs=(dW*cost).sum(axis=1)
    fu=-(W*p.Fz).sum(axis=1)
    sel=(p.T>=t0)&(p.T<t1)
    return dict(price=pr[sel],cost=cs[sel],fund=fu[sel],turn=dW.sum(axis=1)[sel],gross=np.abs(W).sum(axis=1)[sel],T=p.T[sel],W=W[sel],nbook=(W!=0).sum(axis=1)[sel])
def daily(x,T,t0,t1):
    nd=int((t1-t0)//DMS); d=((T-t0)//DMS).astype(int)
    return np.bincount(d,weights=x,minlength=nd)[:nd]
def tstat(d):
    s=d.std(ddof=1); return d.mean()/(s/np.sqrt(len(d))) if s>0 else np.nan
def summarize(ev,t0,t1,hold=None):
    nd=int((t1-t0)//DMS)
    dp=daily(ev['price'],ev['T'],t0,t1); dc=daily(-ev['cost'],ev['T'],t0,t1); df_=daily(ev['fund'],ev['T'],t0,t1)
    net=dp+dc+df_
    days=pd.to_datetime(t0+np.arange(nd)*DMS,unit='ms')
    out=dict(nd=nd,mean_bps=net.mean()*1e4,t=tstat(net),price_bps=dp.mean()*1e4,price_t=tstat(dp),fund_bps=df_.mean()*1e4,cost_bps=dc.mean()*1e4,
             nofund_bps=(dp+dc).mean()*1e4,nofund_t=tstat(dp+dc),turn_day=ev['turn'].sum()/nd,gross_avg=ev['gross'].mean(),
             invested=(ev['gross']>0).mean())
    s=pd.Series(net,index=days)
    out['year']={int(y):float(v.mean()*1e4) for y,v in s.groupby(s.index.year)}
    out['years_pos']=bool(all(v>0 for v in out['year'].values()))
    out['worst_day_bps']=net.min()*1e4
    wk=s.resample('W').sum(); out['worst_week_bps']=wk.min()*1e4
    cs=np.cumsum(net); out['mdd_bps']=float((np.maximum.accumulate(cs)-cs).max()*1e4)
    mo=s.resample('MS').sum()
    out['m1x_mean_pct']=mo.mean()*100; out['m1x_worst_pct']=mo.min()*100; out['m3x_mean_pct']=mo.mean()*300; out['m3x_worst_pct']=mo.min()*300
    out['pos_months']=float((mo>0).mean())
    if hold:
        tot=(ev['price']+(-ev['cost'])+ev['fund']).sum(); out['per_reb_bps']=tot*1e4*hold/ max(len(ev['T']),1)
    out['maxbook']=int(ev['nbook'].max()); out['avgbook']=float(ev['nbook'][ev['gross']>0].mean()) if (ev['gross']>0).any() else 0
    out['_net']=net
    return out
