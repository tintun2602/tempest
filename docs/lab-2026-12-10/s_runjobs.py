#!/usr/bin/env python3
"""Run lab jobs from a spec: python3 s_runjobs.py <stage> ; stages defined below.
Each job = (name, extra env dict, risk pct); it runs the five windows (4/734/1464 x 730 days, 704/1434 x 100 days) with s_run.sh in 4 parallel processes."""
import subprocess, sys, os, itertools
from concurrent.futures import ThreadPoolExecutor
SIM='/tmp/claude-0/s/992696304241/scratchpad/labsim'
WIN=[(4,730),(734,730),(1464,730),(704,100),(1434,100)]
PYR=dict(LAB_PYRAMID_N='3',LAB_PYRAMID_STEP_ATR='0.5',LAB_PYRAMID_STOP='S1',LAB_PYRAMID_KEEP='0.5')
def jobs(stage):
    J=[]
    if stage=='A':   # no pyramid, risk 1 %
        J.append(('S_BASE0',{},1))
        for k in ('2.0','1.5','1.25','1.0','0.75','0.5','0.33','0.25'):
            J.append((f'S_A_k{k}',{'LAB_STOP_ATR':k},1))
    if stage=='B':   # live pyramid with caps (risk 1 %)
        for k in ('1.5','1.0','0.75','0.5','0.33'):
            for f in ('0.30','0.20'):
                for X in ('10','20'):
                    e=dict(PYR); e.update(LAB_STOP_ATR=k,LAB_PYRAMID_LIQ=f'{f}:3',LAB_PYRAMID_MAXX=f'{f}:{X}:9.5')
                    J.append((f'S_B_k{k}_f{f}_X{X}',e,1))
    if stage in ('HA','HB'):
        J=[('H'+n,dict(e,LAB_STOP_HOURLY='1'),r) for n,e,r in jobs(stage[1])]
    return J
def run(a):
    name,env,risk,end,days=a
    e=dict(os.environ); e.update(env); e['LAB_TRADES_HELD']='1'
    subprocess.run([f'{SIM}/s_run.sh',name,str(end),str(days),str(risk)],env=e,check=True)
if __name__=='__main__':
    stage=sys.argv[1]; J=jobs(stage) if stage in ('A','B','HA','HB') else eval(open(stage).read())
    tasks=[(n,e,r,en,d) for n,e,r in J for en,d in WIN]
    with ThreadPoolExecutor(4) as ex: list(ex.map(run,tasks))
    print('done',stage,len(tasks))
