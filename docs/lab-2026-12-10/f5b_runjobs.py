#!/usr/bin/env python3
import subprocess, os, sys
from concurrent.futures import ThreadPoolExecutor
SIM='/tmp/claude-0/s/992696304241/scratchpad/labsim'
WIN=[(4,730),(734,730),(1464,730),(704,100),(1434,100)]
TR={'d':'1d','h4':'4h','h1':'1h'}
COST={'':{}, 'h':dict(TAKER_FEE_BPS='2.5',MAKER_FEE_BPS='1',SLIPPAGE_BPS='2.5'), 'z':dict(TAKER_FEE_BPS='0',MAKER_FEE_BPS='0',SLIPPAGE_BPS='0')}
CFG={}   # name -> env
for iv,ivn in (('5m','5'),('15m','15')):
    for t,tn in TR.items():
        CFG[f'M{ivn}{t}']=dict(F_STRAT='mean_reversion',LAB_ONLY='mean_reversion',F_SIG=iv,F_TREND=tn)
        CFG[f'M{ivn}{t}n']=dict(F_STRAT='mean_reversion',LAB_ONLY='mean_reversion',F_SIG=iv,F_TREND=tn,F_GATE='0')
        CFG[f'P{ivn}{t}']=dict(F_STRAT='trend_pullback',LAB_ONLY='trend_pullback',F_SIG=iv,F_TREND=tn)
def run(a):
    name,e_,end,days,risk=a
    log=f'{SIM}/fout5b/{name}_e{end}_d{days}.log'
    if os.path.exists(log) and 'LAB_REPORT' in open(log,errors='ignore').read(): return
    e=dict(os.environ); e.update(e_); e.update(LAB_TRADES_HELD='1',LAB_NOW_MS='1797260400000',LAB_NO_GRID='1')
    subprocess.run([f'{SIM}/f5b_run.sh',name,str(end),str(days),risk],env=e,check=True)
if __name__=='__main__':
    names=sys.argv[2].split(',') if len(sys.argv)>2 else list(CFG)
    risk=sys.argv[1]
    tasks=[(n+('r' if risk!='1' else '')+cs,dict(CFG[n],**COST[cs]),en,d,risk) for n in names for cs in COST for en,d in WIN]
    with ThreadPoolExecutor(4) as ex: list(ex.map(run,tasks))
    print('done',len(tasks))
