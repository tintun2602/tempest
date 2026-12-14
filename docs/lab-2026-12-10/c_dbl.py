"""Double bootstrap for the cadence pairs (pool all, 12 and 24 months, f=0.20 and 0.30). Writes cout/C4.md."""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
D=pd.read_pickle('cout/c_D.pkl'); NO=120; NI=500
def pairs(f):
    b=f'B f={f:.2f} '
    return [(b+'M4','A M4'),(b+'M5','A M5'),(b+'M6','A M5'),('A M5','A M4'),(b+'M5',b+'M4'),(b+'M6',b+'M4')]
out=open('cout/C4.md','w'); P=lambda x='':out.write(x+'\n')
P('## C4. Double bootstrap of the differences (pool all months 2021-01..2026-11, capm 9.5, 3 slots)\n')
P('Outer: 120 resamples of the calendar months (an alternative history); inner: 500 month-block paths on each, same draws for both rows. Cell = median [2.5 %, 97.5 %] of (first row minus second row) in percentage points, and the share of resamples where the first row is ahead in P(goal). A M6 = A M5 (the add stop does not exist without a pyramid). Both rows of a pair are run at the same f.\n')
P('| f | first row | second row | horizon | difference in P(goal) | ahead | difference in P(ruin) |'); P('|---|---|---|---|---|---|---|')
m0,m1=POOLS['all']; mths=list(pd.period_range(m0,m1,freq='M'))
for f in (0.30,0.20):
    rng=np.random.default_rng(777)
    outer=[[mths[i] for i in rng.integers(0,len(mths),len(mths))] for _ in range(NO)]
    draws=[rng.integers(0,len(mths),size=(NI,24)).astype(np.int64) for _ in range(NO)]
    cache={}
    for a,b in pairs(f):
        for H in (24,12):
            g=[];r=[]
            for k in range(NO):
                res=[]
                for lab in (a,b):
                    key=(lab,k)
                    if key not in cache:
                        bl=blocks(arr(D[lab][0]),outer[k]); cache[key]={}
                        for HH in (12,24):
                            E,S,_=boot(*bl,draws[k],HH,SLOT,f,3,True,C_LIVE); cache[key][HH]=((S==1).mean(),(S==2).mean())
                    res.append(cache[key][H])
                g.append(res[0][0]-res[1][0]); r.append(res[0][1]-res[1][1])
            g=np.array(g)*100; r=np.array(r)*100
            P(f"| {f:.2f} | {a} | {b} | {H} m | {np.median(g):+.1f} [{np.percentile(g,2.5):+.1f}, {np.percentile(g,97.5):+.1f}] | {100*(g>0).mean():.0f} % | {np.median(r):+.1f} [{np.percentile(r,2.5):+.1f}, {np.percentile(r,97.5):+.1f}] |")
        out.flush()
out.close(); print('ok')
