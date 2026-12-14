import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from fam import *
fs=load_all(DEV1); ctx={'BTC':fs[0]}
V3=['all','with','against']
EX_REV=[dict(xt='time',xp=3),dict(xt='time',xp=6),dict(xt='time',xp=12),dict(xt='time',xp=24),dict(xt='ema',xp=48)]
out={}
def go(name,kind,sg,xg,views=V3):
    t=time.time(); df=run_family(name,kind,sg,xg,views,fs,DEV0,DEV1,ctx); df.to_pickle(f'/tmp/claude-0/s/992696304241/scratchpad/research/taker/res_{name}.pkl')
    print(name,len(df),'configs',round(time.time()-t),'s','best mean',df['mean'].max(),'best t',df['t'].max(),flush=True)
which=sys.argv[1:]
if 'F1' in which: go('F1','flush',grid(k=[2.5,3.5,4.5,6],m=[1,2.5],ts=[0,0.6],rg=[0,30]),EX_REV)
if 'F2' in which: go('F2','fail',grid(N=[24,72,288],mr=[0,25]),[dict(xt='tgt',xp=1,mb=36),dict(xt='tgt',xp=2,mb=36),dict(xt='time',xp=6),dict(xt='time',xp=12)])
if 'F3' in which: go('F3','impulse',grid(k=[2,3,4],m=[1.5,3],rg=[0,30]),[dict(xt='time',xp=3),dict(xt='time',xp=12),dict(xt='trail',xp=2),dict(xt='trail',xp=3)])
if 'F4' in which: go('F4','leadlag',grid(k=[2,3,4],z0=[0,1]),[dict(xt='time',xp=1),dict(xt='time',xp=2),dict(xt='time',xp=3)],['all'])
if 'F5' in which:
    sg=grid(n=[1,3,6],z=[1.5,2.5],mode=['mom','rev'])+grid(n=[3,6],z=[1.5,2.5],mode=['abs'])
    go('F5','flow',sg,[dict(xt='time',xp=3),dict(xt='time',xp=6),dict(xt='time',xp=12)])
if 'F7' in which:
    import pandas as pd
    parts=[]
    for tr in [2,3]:
        df=run_family('F7','chan',grid(N=[48,96,288],rg=[20,30,45],tr=[tr]),[dict(xt='trail',xp=tr,mb=288)],V3,fs,DEV0,DEV1,ctx); parts.append(df)
    df=pd.concat(parts,ignore_index=True); df.to_pickle('/tmp/claude-0/s/992696304241/scratchpad/research/taker/res_F7.pkl'); print('F7',len(df),df['mean'].max(),df['t'].max())
if 'F9' in which:
    go('F9a','pdsweep',grid(mr=[0,25]),[dict(xt='time',xp=12),dict(xt='tgt',xp=1,mb=72),dict(xt='tgt',xp=2,mb=72)])
    go('F9b','compress',grid(M=[12,36]),[dict(xt='time',xp=12),dict(xt='trail',xp=2)])
