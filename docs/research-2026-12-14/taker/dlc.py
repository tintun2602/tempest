import subprocess, os, json, datetime as dt
from concurrent.futures import ThreadPoolExecutor
coins=json.load(open('coins30.json'))
def get(job):
    url,p=job
    if os.path.exists(p): return
    r=subprocess.run(['curl','-s','-f','-m','90','-o',p+'.tmp',url])
    if r.returncode==0: os.rename(p+'.tmp',p)
    elif os.path.exists(p+'.tmp'): os.remove(p+'.tmp')
months=[f'{y}-{m:02d}' for y in (2021,2022,2023,2024) for m in range(1,13) if (y,m)>=(2021,12) and (y,m)<=(2024,6)]
jobs=[]
for s in coins:
    for m in months: jobs.append((f'https://data.binance.vision/data/futures/um/monthly/klines/{s}/5m/{s}-5m-{m}.zip',f'coins/{s}-5m-{m}.zip'))
    for y in (2022,2023,2024):
        for mm in range(1,13):
            if (y,mm)<=(2024,6): jobs.append((f'https://data.binance.vision/data/futures/um/monthly/klines/{s}/1d/{s}-1d-{y}-{mm:02d}.zip',f'coins/{s}-1d-{y}-{mm:02d}.zip'))
with ThreadPoolExecutor(10) as ex: list(ex.map(get,jobs))
print('klines done',flush=True)
d=dt.date(2022,1,1); mj=[]
while d<=dt.date(2024,6,30):
    for s in coins: mj.append((f'https://data.binance.vision/data/futures/um/daily/metrics/{s}/{s}-metrics-{d}.zip',f'coins/{s}-metrics-{d}.zip'))
    d+=dt.timedelta(1)
with ThreadPoolExecutor(14) as ex: list(ex.map(get,mj))
print('done')
