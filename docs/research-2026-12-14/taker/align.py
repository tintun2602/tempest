import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from rule import *
fs=load_all(DEV1)
for d in fs: add_oi(d,DEV1)
# raw metrics stamps: minute/second pattern and gaps
x=load_oi('BTCUSDT',DEV1); ts=pd.to_datetime(x.index,unit='ms')
print('stamp minutes mod 5 all zero:',bool(((x.index//60000)%5==0).all()),' seconds all zero:',bool((x.index%60000==0).all()),' n',len(x),' first',ts[0],' diffs !=5min:',int((np.diff(x.index)!=300000).sum()))
# which bar's activity does stamp T reflect? corr(|dOI_T|, volume of bar with open_time T+k*5m)
res={}
for k in range(-3,3):
    cs=[];cr=[]
    for d in fs:
        oi=pd.Series(d.oi_raw if hasattr(d,'oi_raw') else load_oi(d.sym,DEV1).reindex(d.t).values)   # OI stamped at bar OPEN time T=open_time
        doi=oi.diff().abs().values            # |OI(T)-OI(T-5m)|, stamp T
        v=pd.Series(d.v).shift(-k).values     # volume of bar opening at T+k*5m
        rt=pd.Series(d.rng).shift(-k).values
        m=np.isfinite(doi)&np.isfinite(v)&(d.t>=OI0)
        cs.append(np.corrcoef(doi[m],v[m])[0,1]); cr.append(np.corrcoef(doi[m],rt[m])[0,1])
    res[k]=(np.mean(cs),np.mean(cr))
print('lag k: bar opening at T+5k min  | corr(|dOI stamped T|, volume) | corr(|dOI|, bar range)')
for k,v in res.items(): print(k,round(v[0],3),round(v[1],3))
