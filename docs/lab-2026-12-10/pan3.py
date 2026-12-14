import sys; sys.path.insert(0,'.')
import numpy as np, pandas as pd
from pload import *
V,A=pd.read_pickle('p_data.pkl'); adj=pd.read_pickle('p_adj.pkl'); rb=pd.read_pickle('p_boot.pkl'); ro=pd.read_pickle('p_roll.pkl')
out=open('pyr_tables2.md','w'); P=lambda x='':out.write(x+'\n')
pc=lambda x:f'{100*x:.0f}'
P('## Refusal rerun (lab flag LAB_PYRAMID_LIQ=f:div; refused adds are skipped and use up their step; div = positions sharing the equity, taken as max_open, i.e. the conservative case of all slots full)\n')
P('| entry risk f / div | variant | adds filled | adds refused | trades | total R unadjusted | total R with refusals | worst trade | share of trades with a refusal |'); P('|---|---|---|---|---|---|---|---|---|')
for f,dv in ((0.30,3),(0.30,2),(0.20,3)):
    for name in sorted({k[0] for k in adj}):
        if (name,f,dv) not in adj: continue
        d=adj[(name,f,dv)]; u=V[name]; n=int(name[1])
        if (d.refused.sum()==0): continue
        P(f"| {f:.2f} / {dv} | {name} | {d.adds.sum()} | {d.refused.sum()} | {len(d)} | {u.R.sum():+.1f} | {d.R.sum():+.1f} | {d.R.min():+.1f} | {100*(d.refused>0).mean():.0f} % |")
def sel(pool,f,mo):
    d=rb[(rb.pool==pool)&(rb.f==f)&(rb.mo==mo)]
    return d.sort_values('adj').groupby('var').tail(1).set_index('var'), d[d.adj==0].set_index('var')
P('\n## Sizing ranking (start 54, goal 1000, ruin <12, month-block bootstrap 2000 paths, same draws; R in units of the first fill\'s risk = entry risk f). For S0/S2 variants the refusal-adjusted run is used (the lab refuses adds that the live liquidation check would refuse, equity shared by max_open positions); S1 variants have (almost) no refusals and are unadjusted. "P24 unadj." = without the liquidation check.\n')
for pool in ('all','2023+'):
    for f,mo in ((0.30,3),(0.30,2),(0.20,3),(0.20,2)):
        s,u=sel(pool,f,mo); rp=ro[(ro.f==f)&(ro.mo==mo)].sort_values('adj').groupby('var').tail(1).set_index('var')
        s=s.sort_values('P24',ascending=False)
        P(f'\n**pool {pool}, entry risk f={f:.2f}, max_open {mo}** (rolling = real-order replay of 48 24-month starts)\n')
        P('| rank | variant | P(goal 12m) | P(goal 24m) | P(ruin 12m) | P(ruin 24m) | median final 12m | median 24m | worst trade R | P24 unadj. | rolling P(goal)/P(ruin) 24m |'); P('|'+'---|'*11)
        for i,(name,r) in enumerate(s.iterrows(),1):
            ua=f"{pc(u.loc[name,'P24'])}" if name in u.index else '-'
            P(f"| {i} | {name} | {pc(r.P12)} | {pc(r.P24)} | {pc(r.R12)} | {pc(r.R24)} | {r.med12:.0f} | {r.med24:.0f} | {r.worst:+.1f} | {ua} | {pc(rp.loc[name,'rP24'])}/{pc(rp.loc[name,'rR24'])} |")
out.close(); print(open('pyr_tables2.md').read()[:3500])
