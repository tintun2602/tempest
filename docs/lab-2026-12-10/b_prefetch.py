import json, os, re, urllib.request, sys
from concurrent.futures import ThreadPoolExecutor
SIM='/tmp/claude-0/s/992696304241/scratchpad/labsim'
fl=json.load(open(f'{SIM}/bout/first_last.json')); allsy=json.load(open(f'{SIM}/bout/allsy.json'))
def cname(url): return ''.join(c if (c.isalnum() or c in '.-') else '_' for c in url)
def months(a,b):
    y,m=map(int,a.split('-')); out=[]
    while (y,m)<=tuple(map(int,b.split('-'))):
        out.append(f'{y}-{m:02d}'); y,m=(y+1,1) if m==12 else (y,m+1)
    return out
urls=[]
B='https://data.binance.vision/data/futures/um'
for s in allsy:
    first=fl[s][0]; y,m=map(int,first.split('-')); st=f'{y-1}-{m:02d}' if m<12 else first
    st=max(st,'2019-09')
    for ms in months(st,'2026-11'):
        for iv in ('1d','4h','1h'): urls.append(f'{B}/monthly/klines/{s}/{iv}/{s}-{iv}-{ms}.zip')
        urls.append(f'{B}/monthly/fundingRate/{s}/{s}-fundingRate-{ms}.zip')
    for d in range(1,11):
        for iv in ('1d','4h','1h'): urls.append(f'{B}/daily/klines/{s}/{iv}/{s}-{iv}-2026-12-{d:02d}.zip')
cache=f'{SIM}/cache'; todo=[u for u in urls if not os.path.exists(f'{cache}/{cname(u)}')]
print(len(urls),len(todo),flush=True)
def get(u):
    for _ in range(3):
        try:
            r=urllib.request.urlopen(u,timeout=60); b=r.read()
            tmp=f'{cache}/{cname(u)}.part{os.getpid()}'; open(tmp,'wb').write(b); os.rename(tmp,f'{cache}/{cname(u)}'); return 1
        except urllib.error.HTTPError as e:
            if e.code==404:
                open(f'{cache}/{cname(u)}','wb').close(); return 0
        except Exception: pass
    return -1
with ThreadPoolExecutor(32) as ex: res=list(ex.map(get,todo))
print('ok',res.count(1),'404',res.count(0),'fail',res.count(-1))
