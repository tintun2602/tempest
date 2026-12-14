import os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
D='/tmp/claude-0/s/992696304241/scratchpad/research/data1m/'
syms='BTCUSDT ETHUSDT BNBUSDT XRPUSDT SOLUSDT DOGEUSDT ADAUSDT'.split()
months=[f'{y}-{m:02d}' for y in range(2020,2027) for m in range(1,13)]
months=[m for m in months if '2020-12'<=m<='2026-11']
jobs=[]
for s in syms:
    for m in months:
        jobs.append((f'https://data.binance.vision/data/futures/um/monthly/klines/{s}/1m/{s}-1m-{m}.zip',D+f'{s}-1m-{m}.zip'))
    for d in range(1,15):
        jobs.append((f'https://data.binance.vision/data/futures/um/daily/klines/{s}/1m/{s}-1m-2026-12-{d:02d}.zip',D+f'{s}-1m-2026-12-{d:02d}.zip'))
def go(j):
    u,f=j
    if os.path.exists(f) and os.path.getsize(f)>1000: return 0
    r=subprocess.run(['curl','-s','-f','-m','120','-o',f+'.tmp',u])
    if r.returncode==0: os.rename(f+'.tmp',f); return 1
    if os.path.exists(f+'.tmp'): os.remove(f+'.tmp')
    return -1
with ThreadPoolExecutor(8) as ex: res=list(ex.map(go,jobs))
print(sum(1 for r in res if r==1),'ok',sum(1 for r in res if r==-1),'fail')
for j,r in zip(jobs,res):
    if r==-1: print('FAIL',j[0])
