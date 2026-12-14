import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/broad')
from fams import *
p=build_panel(DEV1); rows=[]
t=time.time()
for fam,g in GRIDS.items():
    for q in expand(g):
        W=build_W(p,fam,q); ev=evaluate(p,W,DEV0,DEV1); r=summarize(ev,DEV0,DEV1,q['hold'])
        r.pop('_net'); r.update(fam=fam,params=q); rows.append(r)
    print(fam,len(rows),round(time.time()-t),flush=True)
df=pd.DataFrame(rows); df.to_pickle(B+'res_dev.pkl')
print(df.groupby('fam').agg(n=('t','size'),pos=('mean_bps',lambda x:(x>0).sum()),t3=('t',lambda x:(x>=3).sum()),maxt=('t','max'),maxmean=('mean_bps','max')))
