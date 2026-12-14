"""Double bootstrap (as pan4.py): how much of a P(goal 24m) / P(ruin 24m) difference between two variants at the same f is the finite history.
Outer: 120 resamples of the calendar months of the pool; inner: 500 month-block paths on each, same draws for both rows. Writes sout/T2dbl.md."""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
V=pd.read_pickle('sout/t1_V.pkl'); NO=120; NI=500
pairs=[('S_A_k1.25','S_A_k1.5',0.30),('S_A_k1.0','S_A_k1.5',0.30),('S_A_k0.75','S_A_k1.5',0.30),('S_A_k1.0','S_A_k1.5',0.20),('S_A_k0.75','S_A_k1.5',0.20),('S_A_k2.0','S_A_k1.5',0.20),
       ('S_B_k1.0_f0.30_X10','S_B_k1.5_f0.30_X10',0.30),('S_B_k1.0_f0.20_X10','S_B_k1.5_f0.20_X10',0.20),('S_B_k0.75_f0.20_X10','S_B_k1.5_f0.20_X10',0.20),
       ('S_B_k1.5_f0.30_X10','S_A_k1.5',0.30),('S_B_k1.5_f0.20_X10','S_A_k1.5',0.20)]
out=open('sout/T2dbl.md','w'); P=lambda x='':out.write(x+'\n')
P('## Double bootstrap: how much of a 24-month difference between two rows at the same f is the finite history\n')
P('Outer: 120 resamples of the calendar months of the pool (an alternative history); inner: 500 month-block paths on each, same draws for both rows, capm 9.5, 3 slots. Cell = median [2.5 %, 97.5 %] of (row minus reference) in percentage points, and the share of resamples where the row is ahead.\n')
P('| pool | f | row | reference | difference in P(goal 24m) | ahead | difference in P(ruin 24m) |'); P('|---|---|---|---|---|---|---|')
for pool in ('all','2023+'):
    m0,m1=POOLS[pool]; mths=list(pd.period_range(m0,m1,freq='M'))
    for a,b,f in pairs:
        rng=np.random.default_rng(777)
        outer=[[mths[i] for i in rng.integers(0,len(mths),len(mths))] for _ in range(NO)]
        draws=[rng.integers(0,len(mths),size=(NI,24)).astype(np.int64) for _ in range(NO)]
        da=arr(V[a][0]); db=arr(V[b][0]); g=[];r=[]
        for k in range(NO):
            res=[]
            for dd in (da,db):
                bl=blocks(dd,outer[k]); E,S,_=boot(*bl,draws[k],24,SLOT,f,3,True,C_LIVE); res.append(((S==1).mean(),(S==2).mean()))
            g.append(res[0][0]-res[1][0]); r.append(res[0][1]-res[1][1])
        g=np.array(g)*100; r=np.array(r)*100
        P(f"| {pool} | {f:.2f} | {a[2:]} | {b[2:]} | {np.median(g):+.1f} [{np.percentile(g,2.5):+.1f}, {np.percentile(g,97.5):+.1f}] | {100*(g>0).mean():.0f} % | {np.median(r):+.1f} [{np.percentile(r,2.5):+.1f}, {np.percentile(r,97.5):+.1f}] |")
        out.flush()
out.close(); print('ok')
