import sys; sys.path.insert(0,'.')
import numpy as np, pandas as pd
from pload import *
from simlib54 import *
V,A=pd.read_pickle('p_data.pkl'); adj=pd.read_pickle('p_adj.pkl')
def arr(d): return d.assign(en=d.entry_time_ms.astype('int64'),ex=d.exit_time_ms.astype('int64'),mq=0.0).sort_values(['en','rk']).reset_index(drop=True)
cands=['P3_0.5_S1','P2_0.5_S1','P4_0.5_S1','P2_0.5_S0','P3_0.5_S2','P2_1.5_S0']
SLOT=31*86400000.0; NO=120; NI=500
ARG=sys.argv[1:]; POOLS={'all':('2021-01','2026-11'),'2023+':('2023-01','2026-11')}
out=open(f'pyr_dbl_{ARG[0]}_{ARG[1]}_{ARG[2]}.md','w'); P=lambda x='':out.write(x+'\n')
P('## Double bootstrap: uncertainty of the P(goal 24m) difference to BASE caused by the finite history\n')
P('Outer: 120 resamples of the calendar months of the pool (an alternative history); inner: 500 month-block paths on each, same draws for BASE and the variant. Cell = median [2.5 %, 97.5 %] of P(variant) - P(BASE) in points, and the share of outer resamples where the variant is ahead. Refusal-adjusted runs for S0/S2.\n')
P('| pool | f | mo | variant | difference in P(goal 24m), points | share of resamples ahead | difference in P(ruin 24m), points |'); P('|---|---|---|---|---|---|---|')
for pool,(m0,m1) in [(ARG[0],POOLS[ARG[0]])]:
    mths=list(pd.period_range(m0,m1,freq='M'))
    for f,mo in [(float(ARG[1]),int(ARG[2]))]:
        rng=np.random.default_rng(777)
        outer=[ [mths[i] for i in rng.integers(0,len(mths),len(mths))] for _ in range(NO)]
        draws=[rng.integers(0,len(mths),size=(NI,24)).astype(np.int64) for _ in range(NO)]
        dfb=arr(V['BASE'])
        res={c:([],[]) for c in cands}; base=[]
        dfc={c:arr(adj[(c,f,mo)] if (c,f,mo) in adj else V[c]) for c in cands}
        for k in range(NO):
            bl=blocks(dfb,outer[k]); E,S,_=boot(*bl,draws[k],24,SLOT,f,mo,True,0.0); pb=((S==1).mean(),(S==2).mean())
            for c in cands:
                bl=blocks(dfc[c],outer[k]); E,S,_=boot(*bl,draws[k],24,SLOT,f,mo,True,0.0)
                res[c][0].append((S==1).mean()-pb[0]); res[c][1].append((S==2).mean()-pb[1])
        for c in cands:
            g=np.array(res[c][0])*100; r=np.array(res[c][1])*100
            P(f"| {pool} | {f:.2f} | {mo} | {c} | {np.median(g):+.1f} [{np.percentile(g,2.5):+.1f}, {np.percentile(g,97.5):+.1f}] | {100*(g>0).mean():.0f} % | {np.median(r):+.1f} [{np.percentile(r,2.5):+.1f}, {np.percentile(r,97.5):+.1f}] |")
        print(pool,f,mo,flush=True)
out.close()
