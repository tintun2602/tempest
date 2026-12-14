import subprocess,os,json
from concurrent.futures import ThreadPoolExecutor
L=json.load(open('listing.json'))
jobs=[]
for c,v in L.items():
    if c=='MATICUSDC': continue
    t=c.replace('USDC','USDT')
    for m in v['twin']:
        if m>='2020-12': jobs.append((f'https://data.binance.vision/data/futures/um/monthly/klines/{t}/1h/{t}-1h-{m}.zip',f'k1h/{t}-{m}.zip'))
    for m in v['fund']:
        jobs.append((f'https://data.binance.vision/data/futures/um/monthly/fundingRate/{t}/{t}-fundingRate-{m}.zip',f'fr/{t}-{m}.zip'))
# also MATIC (USDC ended 2024-09: excluded from universe)
def get(j):
    u,p=j
    if os.path.exists(p): return
    r=subprocess.run(['curl','-s','-f','-m','90','-o',p+'.tmp',u])
    if r.returncode==0: os.rename(p+'.tmp',p)
    elif os.path.exists(p+'.tmp'): os.remove(p+'.tmp')
print(len(jobs),flush=True)
with ThreadPoolExecutor(12) as ex: list(ex.map(get,jobs))
print('done')
