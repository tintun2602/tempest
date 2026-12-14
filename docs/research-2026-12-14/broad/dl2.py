import subprocess,os,json
from concurrent.futures import ThreadPoolExecutor
coins=json.load(open('/tmp/claude-0/s/992696304241/scratchpad/research/taker/coins30.json'))
ms_=[f'{y}-{m:02d}' for y in (2020,2021,2022,2023,2024) for m in range(1,13) if '2020-12'<=f'{y}-{m:02d}'<='2024-06']
jobs=[]
for s in coins:
    for m in ms_:
        jobs.append((f'https://data.binance.vision/data/futures/um/monthly/klines/{s}/1h/{s}-1h-{m}.zip',f'alt/k-{s}-{m}.zip'))
    for m in ['2020-%02d'%i for i in range(1,13)]+[f'{y}-{m:02d}' for y in (2021,2022,2023,2024) for m in range(1,13)]:
        if m<='2024-06': jobs.append((f'https://data.binance.vision/data/futures/um/monthly/fundingRate/{s}/{s}-fundingRate-{m}.zip',f'alt/f-{s}-{m}.zip'))
def get(j):
    u,p=j
    if os.path.exists(p): return
    r=subprocess.run(['curl','-s','-f','-m','90','-o',p+'.tmp',u])
    if r.returncode==0: os.rename(p+'.tmp',p)
    elif os.path.exists(p+'.tmp'): os.remove(p+'.tmp')
with ThreadPoolExecutor(8) as ex: list(ex.map(get,jobs))
print('done')
