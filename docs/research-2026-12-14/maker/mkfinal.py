import json,pandas as pd,grids
fin=[]
allrows=pd.concat([pd.read_csv(f'dev_{f}.csv').assign(fam=f) for f in grids.G])
for f in grids.G:
    d=pd.read_csv(f'dev_{f}.csv'); r=d.sort_values('mean',ascending=False).iloc[0]
    fin.append(dict(family=f,cfg=json.loads(r.cfg),dev_mean=float(r['mean']),dev_t=float(r.t),qualified=False))
d=pd.read_csv('dev_F1_wick.csv'); d=d[d.cfg.map(lambda s:json.loads(s)['mode']=='both')]; r=d.sort_values('mean',ascending=False).iloc[0]
fin.append(dict(family='F1_wick',cfg=json.loads(r.cfg),dev_mean=float(r['mean']),dev_t=float(r.t),qualified=False))
json.dump(dict(note='No configuration met the DEV finalist bar (mean net>0 at 2 bps maker, daily t>=3, 5/7 pairs, all years, neighbours). These 8 are the best DEV mean per family (plus best both-sides wick), listed as near-misses only so that the TEST period can be reported once for them. Parameters frozen.',
  dev_criteria_passed=0,finalists=fin),open('finalists.json','w'),indent=1)
print(len(fin)); print(json.dumps(fin,indent=0)[:1500])
print('configs with mean>0 at 2bp maker:',int((allrows['mean']>0).sum()),'; at 0bp maker:',int((allrows.mean_m0>0).sum()),'; at taker5:',int((allrows.mean_t5>0).sum()),'of',len(allrows))
