import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from fam import *
import glob, zipfile, io
OI0=ms('2022-01-01')
def load_oi(sym,end):
    rows=[]
    for f in sorted(glob.glob(HERE+f'metrics/{sym}-metrics-*.zip')):
        try:
            z=zipfile.ZipFile(f); x=pd.read_csv(io.BytesIO(z.read(z.namelist()[0])))
        except Exception: continue
        rows.append(x[['create_time','sum_open_interest']])
    x=pd.concat(rows); x['t']=pd.to_datetime(x.create_time).astype('int64')//10**6 if False else (pd.to_datetime(x.create_time).values.astype('datetime64[ms]').astype('int64'))
    x=x.drop_duplicates('t').sort_values('t'); x=x[x.t<end+300000]
    return pd.Series(x.sum_open_interest.values,index=x.t.values)
def add_oi(d,end):
    oi=load_oi(d.sym,end)
    d.oi=oi.reindex(d.t+300000).values     # snapshot stamped at the bar's close time (information up to the close)
    d.oi_cov=np.isfinite(d.oi).mean()
    return d
def sig_flush_oi(d,p,ctx=None):
    z=d.ret/d.sigma; rg=d.atr/d.c*1e4>=p['rg']
    w=p['w']; oi=pd.Series(d.oi); chg=(oi/oi.shift(w)-1)
    zo=(chg/chg.rolling(2016).std().shift(1)).values
    base=(d.vr>=1)&rg&((zo<=-p['zo']) if p['zo']>0 else True)
    lg=(z<=-p['k'])&base; sh=(z>=p['k'])&base
    sig=i8(lg*1-sh*1)
    stop=np.where(sig==1,d.l,np.where(sig==-1,d.h,np.nan))
    return sig,stop
SIGFN['flush_oi']=sig_flush_oi
if __name__=='__main__':
    fs=load_all(DEV1)
    for d in fs: add_oi(d,DEV1)
    print({d.sym:round(d.oi_cov,3) for d in fs},flush=True)
    V3=['all','with','against']
    EX=[dict(xt='time',xp=3),dict(xt='time',xp=12),dict(xt='ema',xp=48)]
    # same flush without the OI condition over the same window, as the control
    df=run_family('F1oi','flush_oi',grid(k=[3.5,4.5,6],zo=[0,1.5,3],w=[1,3],rg=[0,30]),EX,V3,fs,OI0,DEV1)
    df.to_pickle(HERE+'res_F1oi.pkl')
    print(len(df),df['mean'].max(),df['t'].max())
    c=['view','s_k','s_zo','s_w','s_rg','xt','xp','n','per_day','gross','mean','t','pairs_pos','years_pos']
    print(df.sort_values('mean',ascending=False)[c].head(10).to_string())
    print(df.groupby(['s_zo','view'])['mean'].mean().unstack())
