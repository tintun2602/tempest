import zipfile, glob, io, sys, os
import pandas as pd, numpy as np
C='/tmp/claude-0/s/992696304241/scratchpad/labsim/cache/'
SYMS=['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT']
COLS=['t','o','h','l','c','v','ct','qv','n','tbv','tbqv','ig']
def read_zip(p):
    z=zipfile.ZipFile(p); d=z.read(z.namelist()[0])
    df=pd.read_csv(io.BytesIO(d),header=None)
    if isinstance(df.iloc[0,0],str) or not str(df.iloc[0,0]).isdigit():
        df=df.iloc[1:]
    df=df.iloc[:,:12]; df.columns=COLS
    return df.astype(float)
def load(sym,iv='5m'):
    fs=sorted(glob.glob(C+f'*klines_{sym}_{iv}_{sym}-{iv}-*.zip'))
    dfs=[read_zip(f) for f in fs]
    df=pd.concat(dfs); 
    t=df.t.values
    t=np.where(t>1e14,t/1000,t)  # microseconds
    df['t']=t.astype('int64')
    df=df.drop_duplicates('t').sort_values('t').reset_index(drop=True)
    return df
if __name__=='__main__':
    iv=sys.argv[1]
    for s in SYMS:
        df=load(s,iv); df.to_pickle(f'/tmp/claude-0/s/992696304241/scratchpad/research/taker/{s}_{iv}.pkl')
        d=np.diff(df.t.values)//1
        print(s,len(df),pd.to_datetime(df.t.iloc[0],unit='ms'),pd.to_datetime(df.t.iloc[-1],unit='ms'),'gaps',(d>(300000 if iv=='5m' else 60000)).sum(), 'maxgap h',d.max()/3.6e6)
