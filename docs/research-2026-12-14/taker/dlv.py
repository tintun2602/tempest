import subprocess, os, sys
from concurrent.futures import ThreadPoolExecutor
syms=open('allsyms.txt').read().split()
def get(job):
    s,m=job; p=f'vol2021/{s}-1d-{m}.zip'
    if os.path.exists(p): return (s,m,True)
    r=subprocess.run(['curl','-s','-f','-m','60','-o',p+'.tmp',f'https://data.binance.vision/data/futures/um/monthly/klines/{s}/1d/{s}-1d-{m}.zip'])
    if r.returncode==0: os.rename(p+'.tmp',p); return (s,m,True)
    if os.path.exists(p+'.tmp'): os.remove(p+'.tmp')
    return (s,m,False)
with ThreadPoolExecutor(14) as ex: r=list(ex.map(get,[(s,'2021-12') for s in syms]))
alive=[s for s,m,ok in r if ok]; print(len(alive),'symbols with data in 2021-12')
jobs=[(s,f'2021-{i:02d}') for s in alive for i in range(1,12)]
with ThreadPoolExecutor(14) as ex: list(ex.map(get,jobs))
open('alive2021.txt','w').write('\n'.join(alive)); print('done')
