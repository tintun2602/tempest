import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/broad')
import pandas as pd, numpy as np
from fams import GRIDS, neighbours
d=pd.read_pickle('res_dev.pkl')
key=lambda fam,q: (fam,tuple(sorted(q.items())))
idx={key(r.fam,r.params):i for i,r in d.iterrows()}
rows=[]
for i,r in d.iterrows():
    nb=neighbours(r.fam,r.params,GRIDS[r.fam]); nbi=[idx[key(r.fam,q)] for q in nb if key(r.fam,q) in idx]
    nbm=d.loc[nbi,'mean_bps'].values
    fundpoint=r.fam in('F1','F2')
    fcond=(r.price_t>=-2) if fundpoint else (r.nofund_bps>0)
    q=dict(i=i,fam=r.fam,params=r.params,mean=r.mean_bps,t=r.t,years=r.years_pos,nb_n=len(nbm),nb_pos=int((nbm>0).sum()),nb_min=float(nbm.min()) if len(nbm) else np.nan,fcond=bool(fcond))
    q['qual']=bool(r.mean_bps>0 and r.t>=3 and r.years_pos and (len(nbm)==0 or (nbm>0).all()) and fcond)
    rows.append(q)
s=pd.DataFrame(rows); s.to_pickle('select.pkl')
pd.set_option('display.width',250); pd.set_option('display.max_colwidth',80)
print(s[s.t>=2.8].sort_values('t',ascending=False).to_string())
print('qualifying:',s.qual.sum())
