import subprocess,re,json
from concurrent.futures import ThreadPoolExecutor
usdc=open('usdc_all.txt').read().split()
def months(sym,kind):
    u=f"https://s3-ap-northeast-1.amazonaws.com/data.binance.vision?delimiter=/&prefix=data/futures/um/monthly/{kind}/{sym}/&max-keys=1000"
    if kind=='klines': u=u.replace(f'{sym}/&',f'{sym}/1h/&')
    x=subprocess.run(['curl','-s','-m','60',u],capture_output=True,text=True).stdout
    return sorted(set(re.findall(r'-(\d{4}-\d{2})\.zip<',x)))
def job(c):
    t=c.replace('USDC','USDT')
    return c,dict(usdc=months(c,'klines'),twin=months(t,'klines'),fund=months(t,'fundingRate'))
with ThreadPoolExecutor(8) as ex: r=dict(ex.map(job,usdc))
out={}
for c,v in r.items():
    out[c]={k:(x[0],x[-1],len(x)) if x else None for k,x in v.items()}
json.dump(r,open('listing.json','w')); 
for c,v in out.items(): print(c,v)
