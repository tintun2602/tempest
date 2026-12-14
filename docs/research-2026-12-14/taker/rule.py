import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from run_dev4 import *      # add_oi, sig_flush_oi, feats, run_sym, stats ...
import zipfile, io, glob
FROZEN=dict(k=6.0,zo=6.0,w=6,rg=30)
def rule_trades(d,valid_from,epx=None):
    sig,stop=sig_flush_oi(d,FROZEN)
    sig=apply_view(d,sig,'against')
    d.valid=(d.t>=valid_from)
    cond=((d.c>=d.ema36)*1+(d.c<=d.ema36)*2).astype(np.int8)
    return run_sym(d,sig,stop,cond=cond,maxb=48,epx=epx)
def detail(rs,t0,t1,mult=1.0,fee=FEE):
    st=stats(rs,t0,t1,mult,fee)
    x=[];sy=[];hold=[]
    for r in rs:
        m=(r.t>=t0)&(r.t<t1); x.append(net(r,mult,fee)[m]); hold.append((r.tx-r.ti-1)[m])
    x=np.concatenate(x); hold=np.concatenate(hold)
    st['worst_trade']=float(x.min()) if len(x) else np.nan; st['med']=float(np.median(x)) if len(x) else np.nan
    st['hold_min']=float(hold.mean()*5) if len(x) else np.nan
    st['best_trade']=float(x.max()) if len(x) else np.nan
    return st
def load1m_open(sym,end):
    fs=sorted(glob.glob(f'/tmp/claude-0/s/992696304241/scratchpad/research/data1m/{sym}-1m-*.zip'))
    parts=[]
    for f in fs:
        d=read_zip(f); parts.append(d[['t','o']])
    d=pd.concat(parts).drop_duplicates('t').sort_values('t')
    t=d.t.values.astype('int64'); t=np.where(t>1e14,t//1000,t)
    return pd.Series(d.o.values,index=t)
