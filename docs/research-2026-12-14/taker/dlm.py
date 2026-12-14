import subprocess, os, sys, datetime as dt
from concurrent.futures import ThreadPoolExecutor
S=['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT']
a=dt.date.fromisoformat(sys.argv[1]); b=dt.date.fromisoformat(sys.argv[2])
jobs=[]
d=a
while d<=b:
    for s in S: jobs.append((s,d.isoformat()))
    d+=dt.timedelta(1)
def f(j):
    s,d=j; p=f'metrics/{s}-metrics-{d}.zip'
    if os.path.exists(p): return
    r=subprocess.run(['curl','-s','-f','-m','60','-o',p+'.tmp',f'https://data.binance.vision/data/futures/um/daily/metrics/{s}/{s}-metrics-{d}.zip'])
    if r.returncode==0: os.rename(p+'.tmp',p)
    elif os.path.exists(p+'.tmp'): os.remove(p+'.tmp')
with ThreadPoolExecutor(14) as ex: list(ex.map(f,jobs))
print('done')
