#!/usr/bin/env python3
import subprocess, os, json, sys, time
from concurrent.futures import ThreadPoolExecutor
SIM='/tmp/claude-0/s/992696304241/scratchpad/labsim'
WIN=[(4,730),(734,730),(1464,730),(704,100),(1434,100)]
allsy=json.load(open(f'{SIM}/bout/allsy.json')); sets=json.load(open(f'{SIM}/bout/sets.json'))
u7=sets['U7']; rest=[s for s in allsy if s not in u7]
B=8; batches={f'G{i//B:02d}':rest[i:i+B] for i in range(0,len(rest),B)}
batches['U7']=u7
COST={'':{}, 'w':dict(SLIPPAGE_BPS='15')}   # 5 + 5 ; 5 + 15 (fee 5, slippage 15)
def run(a):
    name,pairs,e_,end,days=a
    log=f'{SIM}/bout/{name}_e{end}_d{days}.log'
    if os.path.exists(log) and 'LAB_REPORT' in open(log,errors='ignore').read(): return
    e=dict(os.environ); e.update(e_); e.update(B_PAIRS=','.join(pairs),LAB_TRADES_HELD='1',LAB_NOW_MS='1797260400000',LAB_ONLY_BREAKOUT='1',LAB_NO_GRID='1')
    t=time.time(); subprocess.run([f'{SIM}/b_run.sh',name,str(end),str(days),'1'],env=e,check=False)
    open(f'{SIM}/bout/runtime.txt','a').write(f'{name} {end} {days} {time.time()-t:.1f}\n')
if __name__=='__main__':
    only=sys.argv[2].split(',') if len(sys.argv)>2 else None
    tasks=[]
    for n,p in batches.items():
        if only and n not in only: continue
        for cs,ce in COST.items():
            if n=='U7' and cs: continue
            for en,d in WIN: tasks.append((n+cs,p,ce,en,d))
    with ThreadPoolExecutor(int(sys.argv[1])) as ex: list(ex.map(run,tasks))
    print('done',len(tasks))
