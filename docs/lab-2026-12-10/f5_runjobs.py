#!/usr/bin/env python3
import subprocess, os, time
from concurrent.futures import ThreadPoolExecutor
SIM='/tmp/claude-0/s/992696304241/scratchpad/labsim'
WIN=[(4,730),(734,730),(1464,730),(704,100),(1434,100)]
ROWS={'F0':('4h','1d','96'),'F1':('5m','1d','96'),'F2':('5m','4h','96'),'F3':('5m','1h','96'),'F4':('5m','1d','288'),'F5':('15m','1d','96'),'F6':('15m','4h','96'),'F7':('15m','1h','96')}
COST={'':{}, 'h':dict(TAKER_FEE_BPS='2.5',MAKER_FEE_BPS='1',SLIPPAGE_BPS='2.5'), 'z':dict(TAKER_FEE_BPS='0',MAKER_FEE_BPS='0',SLIPPAGE_BPS='0')}
def run(a):
    name,e_,end,days=a
    log=f'{SIM}/fout5/{name}_e{end}_d{days}.log'
    if os.path.exists(log) and 'LAB_REPORT' in open(log,errors='ignore').read(): return
    e=dict(os.environ); e.update(e_); e.update(LAB_TRADES_HELD='1',LAB_NOW_MS='1797260400000',LAB_ONLY_BREAKOUT='1',LAB_NO_GRID='1')
    t=time.time(); subprocess.run([f'{SIM}/f5_run.sh',name,str(end),str(days),'1'],env=e,check=True)
    open(f'{SIM}/fout5/runtime.txt','a').write(f'{name} {end} {days} {time.time()-t:.1f}\n')
tasks=[]
for cs in ('','h','z'):
    for r,(sg,tr,br) in ROWS.items():
        env=dict(F_SIG=sg,F_TREND=tr,F_BARS=br,**COST[cs])
        if br=='288': env['LAB_SIGNAL_WINDOW']='300'
        for en,d in WIN: tasks.append((r+cs,env,en,d))
with ThreadPoolExecutor(4) as ex: list(ex.map(run,tasks))
print('done',len(tasks))
