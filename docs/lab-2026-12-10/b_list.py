import urllib.request, re, json
from concurrent.futures import ThreadPoolExecutor
syms=json.load(open('all_syms.json'))
want=[s for s in syms if s.endswith('USDT') or s.endswith('USDC')]
def f(s):
    u=f'https://s3-ap-northeast-1.amazonaws.com/data.binance.vision?delimiter=/&prefix=data/futures/um/monthly/klines/{s}/4h/'
    for _ in range(3):
        try:
            t=urllib.request.urlopen(u,timeout=60).read().decode(); break
        except Exception as e: t=''
    m=sorted(re.findall(r'-4h-(\d{4}-\d{2})\.zip</Key>',t))
    return s,(m[0],m[-1],len(m)) if m else None
with ThreadPoolExecutor(16) as ex: r=dict(ex.map(f,want))
json.dump(r,open('first_last.json','w')); print(len(want),sum(v is not None for v in r.values()))
