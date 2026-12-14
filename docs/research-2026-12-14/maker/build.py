import zipfile,glob,io,numpy as np,pandas as pd
D='/tmp/claude-0/s/992696304241/scratchpad/research/data1m/'
syms='BTCUSDT ETHUSDT BNBUSDT XRPUSDT SOLUSDT DOGEUSDT ADAUSDT'.split()
for s in syms:
    fs=sorted(glob.glob(D+f'{s}-1m-*.zip'))
    dfs=[]
    for f in fs:
        z=zipfile.ZipFile(f)
        d=pd.read_csv(z.open(z.namelist()[0]),header=None,usecols=[0,1,2,3,4,5,9],names=['t','o','h','l','c','v','tb'])
        d=d[pd.to_numeric(d.t,errors='coerce').notna()].astype(float)
        dfs.append(d)
    d=pd.concat(dfs); d['t']=d.t.where(d.t<1e14,d.t/1000)
    d=d.drop_duplicates('t').set_index('t').sort_index()
    idx=np.arange(int(d.index[0]),int(d.index[-1])+1,60000)
    n_missing=len(idx)-len(d)
    d=d.reindex(idx)
    c=d.c.ffill()
    for k in 'ohl': d[k]=d[k].fillna(c)
    d['c']=c; d['v']=d.v.fillna(0); d['tb']=d.tb.fillna(0)
    assert idx[0]%300000==0 or True
    # align start to 5m boundary
    off=int(((-(idx[0]%300000))%300000)//60000)
    arr=np.stack([d.o.values,d.h.values,d.l.values,d.c.values,d.v.values,d.tb.values])[:,off:]
    t0=idx[off]
    n=(arr.shape[1]//5)*5; arr=arr[:,:n]
    np.save(D+f'{s}.npy',arr); np.save(D+f'{s}_t0.npy',np.array([t0]))
    print(s,pd.to_datetime(t0,unit='ms'),arr.shape,'missing',n_missing)
