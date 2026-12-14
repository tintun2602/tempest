import sys,os; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/broad')
from fams import *
OUT=B+'test_result.json'; assert not os.path.exists(OUT),'TEST already used'
fin=json.load(open(B+'finalists.json'))['finalists']
p=build_panel(TEST1); print('panel',p.n,flush=True)
res={}
for f in fin:
    fam='F4' if f['family'].startswith('F4') else 'F1'; q=f['params']
    W=build_W(p,fam,q)
    for per,(a,b) in {'DEV':(DEV0,DEV1),'TEST':(TEST0,TEST1)}.items():
        for lab,cost in [('base',p.cost),('x1.5',p.cost*1.5),('fee5',p.cost5)]:
            ev=evaluate(p,W,a,b,cost); r=summarize(ev,a,b,q['hold']); r.pop('_net')
            res[f"{f['id']}|{per}|{lab}"]=json.loads(json.dumps(r,default=float))
json.dump(res,open(OUT,'w'),indent=1)
for k,v in res.items(): print(k,round(v['mean_bps'],1),round(v['t'],2),'price',round(v['price_bps'],1),'fund',round(v['fund_bps'],1),'cost',round(v['cost_bps'],1))
